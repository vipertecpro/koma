<?php

namespace App\Services;

use App\Exceptions\Api\ApiFailed;
use App\Exceptions\Api\InvalidInput;
use App\Exceptions\Api\NotFound;
use App\Exceptions\Api\TooManyAttempts;
use App\Exceptions\Api\Unauthenticated;
use App\Exceptions\Api\Unreachable;
use Closure;
use Illuminate\Http\Client\ConnectionException;
use Illuminate\Http\Client\PendingRequest;
use Illuminate\Http\Client\Response;
use Illuminate\Http\UploadedFile;
use Illuminate\Support\Facades\Http;

/**
 * Koma's Rust API, called from PHP. On a phone this PHP runs on the device, so the request
 * goes from the app straight to the API: no browser in between, so no CORS.
 *
 * Every call except status() throws a subclass of ApiFailed when the API can't do what was
 * asked: Unauthenticated (401), NotFound (404), InvalidInput (422), TooManyAttempts (429) or
 * Unreachable. Each one knows how to render itself, so controllers only catch what they handle.
 */
class KomaApi
{
    public function __construct(private readonly TokenStore $tokens) {}

    /**
     * Asks the API who it is. Answers what the home screen's status panel shows: the API's
     * versions when it replied as expected, or the reason it couldn't be used.
     *
     * @return array{online: true, url: string, app: string, api: string, version: string, laravelRust: string}|array{online: false, url: string, reason: 'ca_missing'|'unreachable'|'http_error'|'bad_payload', status: int|null}
     */
    public function status(): array
    {
        $url = $this->baseUrl();

        try {
            $response = $this->request()->get('/api/v1/meta');
        } catch (Unreachable $e) {
            return $this->offline($url, $e->reason);
        } catch (ConnectionException) {
            return $this->offline($url, 'unreachable');
        }

        if ($response->failed()) {
            return $this->offline($url, 'http_error', $response->status());
        }

        $meta = $response->json();

        foreach (['app', 'api', 'version', 'laravel_rust'] as $key) {
            if (! is_string($meta[$key] ?? null)) {
                return $this->offline($url, 'bad_payload', $response->status());
            }
        }

        return [
            'online' => true,
            'url' => $url,
            'app' => $meta['app'],
            'api' => $meta['api'],
            'version' => $meta['version'],
            'laravelRust' => $meta['laravel_rust'],
        ];
    }

    /**
     * Trades an email and password (and the authenticator code, for accounts with two-step
     * sign-in) for a token. A missing or wrong code is an InvalidInput with a "code" error.
     *
     * @return array{token: string, user: array<string, mixed>}
     */
    public function signIn(string $email, string $password, string $deviceName, ?string $code = null): array
    {
        $body = $this->json(fn () => $this->request()->post('/api/v1/tokens', array_filter([
            'email' => $email,
            'password' => $password,
            'device_name' => $deviceName,
            'code' => $code,
        ], fn ($value) => $value !== null)));

        if (! is_string($body['token'] ?? null) || ! is_array($body['user'] ?? null)) {
            throw new ApiFailed('bad_payload', 200);
        }

        return ['token' => $body['token'], 'user' => $this->person($body['user'])];
    }

    /**
     * Revokes the stored token on the server, or $token when given. A token that's already gone
     * counts as done.
     */
    public function signOut(?string $token = null): void
    {
        try {
            $this->send(fn () => $this->authorized($token)->delete('/api/v1/tokens/current'));
        } catch (Unauthenticated) {
            //
        }
    }

    /**
     * @return array{me: array<string, mixed>, profile: array<string, mixed>}
     */
    public function me(): array
    {
        $body = $this->json(fn () => $this->authorized()->get('/api/v1/me'));

        return [
            'me' => $this->person($this->expectArray($body, 'me')),
            'profile' => $this->person($this->expectArray($body, 'profile')),
        ];
    }

    /**
     * @return array{profile: array<string, mixed>, following: bool}
     */
    public function profile(string $handle): array
    {
        $body = $this->json(fn () => $this->authorized()->get($this->userPath($handle)));

        return [
            'profile' => $this->person($this->expectArray($body, 'profile')),
            'following' => (bool) ($body['following'] ?? false),
        ];
    }

    /** @return bool Whether the signed-in fan now follows them. */
    public function follow(string $handle): bool
    {
        return (bool) ($this->json(fn () => $this->authorized()->post($this->userPath($handle, 'follow')))['following'] ?? false);
    }

    /** @return bool Whether the signed-in fan still follows them. */
    public function unfollow(string $handle): bool
    {
        return (bool) ($this->json(fn () => $this->authorized()->delete($this->userPath($handle, 'follow')))['following'] ?? false);
    }

    /**
     * One page of the people following $handle, newest first.
     *
     * @return array{data: list<array<string, mixed>>, next: string|null}
     */
    public function followers(string $handle, ?string $before = null): array
    {
        return $this->connections($handle, 'followers', $before);
    }

    /**
     * One page of the people $handle follows, newest first.
     *
     * @return array{data: list<array<string, mixed>>, next: string|null}
     */
    public function following(string $handle, ?string $before = null): array
    {
        return $this->connections($handle, 'following', $before);
    }

    /**
     * One page of 24 series, most watched first, optionally filtered by title.
     *
     * @return array{data: list<array<string, mixed>>, page: int, has_more: bool}
     */
    public function browseSeries(string $q = '', int $page = 1): array
    {
        $body = $this->json(fn () => $this->authorized()->get('/api/v1/series', array_filter([
            'q' => trim($q),
            'page' => $page > 1 ? $page : null,
        ])));

        return [
            'data' => $this->records($body, 'data'),
            'page' => (int) ($body['page'] ?? $page),
            'has_more' => (bool) ($body['has_more'] ?? false),
        ];
    }

    /**
     * A series with its cast, its episodes, the fan's watchlist entry, and the episode numbers
     * whose discussion stays under the spoiler shield for them. The synopsis comes from Wikipedia
     * when synopsis_url is set, so the screen credits it.
     *
     * The real places the story is set in come too, with whether the fan has stamped each one.
     *
     * @return array{series: array<string, mixed>, synopsis: string|null, synopsis_url: string|null, tags: list<string>, cast: list<array<string, mixed>>, episodes: list<array<string, mixed>>, entry: array<string, mixed>|null, covered: list<int>, places: list<array<string, mixed>>}
     */
    public function series(string $slug): array
    {
        $body = $this->json(fn () => $this->authorized()->get($this->seriesPath($slug)));

        return [
            'series' => $this->expectArray($body, 'series'),
            'synopsis' => $this->stringOrNull($body, 'synopsis'),
            'synopsis_url' => $this->stringOrNull($body, 'synopsis_url'),
            'tags' => array_values(array_filter($this->expectArray($body, 'tags'), 'is_string')),
            'cast' => $this->records($body, 'cast'),
            'episodes' => $this->records($body, 'episodes'),
            'entry' => is_array($body['entry'] ?? null) ? $body['entry'] : null,
            'covered' => array_values(array_map('intval', array_filter($this->expectArray($body, 'covered'), 'is_numeric'))),
            'places' => $this->records($body, 'places'),
        ];
    }

    /**
     * A character, the series they appear in (best known first), and the rest of the cast of
     * that first series. The biography comes from Wikipedia when biography_url is set. Bonds are
     * what ties fans to them: their birthday, how many hold them as their 推し, and whether this fan does.
     *
     * @return array{character: array<string, mixed>, appearances: list<array<string, mixed>>, costars: list<array<string, mixed>>, bonds: array<string, mixed>}
     */
    public function character(string $slug): array
    {
        $body = $this->json(fn () => $this->authorized()->get($this->characterPath($slug)));

        return [
            'character' => $this->expectArray($body, 'character'),
            'appearances' => $this->records($body, 'appearances'),
            'costars' => $this->records($body, 'costars'),
            'bonds' => $this->expectArray($body, 'bonds'),
        ];
    }

    /**
     * Makes the character the fan's 推し (one at a time: the last one is let go).
     *
     * @return array{character: array<string, mixed>, bonds: array<string, mixed>}
     */
    public function chooseOshi(string $slug): array
    {
        return $this->bonds(fn () => $this->authorized()->put($this->characterPath($slug, 'oshi')));
    }

    /** @return array{character: array<string, mixed>, bonds: array<string, mixed>} */
    public function releaseOshi(string $slug): array
    {
        return $this->bonds(fn () => $this->authorized()->delete($this->characterPath($slug, 'oshi')));
    }

    /**
     * Wishes the character a happy birthday. Only on the day, in Japan; any other day is an
     * InvalidInput with a "character" error.
     *
     * @return array{character: array<string, mixed>, bonds: array<string, mixed>}
     */
    public function wish(string $slug): array
    {
        return $this->bonds(fn () => $this->authorized()->post($this->characterPath($slug, 'wishes')));
    }

    /**
     * Stamps a real place in the fan's pilgrimage book. Only the place goes to the server: the
     * phone decides whether the fan is there.
     *
     * @return array{stamped: bool, stamps_count: int}
     */
    public function stamp(int $place): array
    {
        $body = $this->json(fn () => $this->authorized()->post("/api/v1/places/{$place}/stamps"));

        return ['stamped' => (bool) ($body['stamped'] ?? false), 'stamps_count' => (int) ($body['stamps_count'] ?? 0)];
    }

    /**
     * Takes a stamp back out of the fan's book.
     *
     * @return array{stamped: bool, stamps_count: int}
     */
    public function unstamp(int $place): array
    {
        $body = $this->json(fn () => $this->authorized()->delete("/api/v1/places/{$place}/stamps"));

        return ['stamped' => (bool) ($body['stamped'] ?? false), 'stamps_count' => (int) ($body['stamps_count'] ?? 0)];
    }

    /**
     * The fan's own card: their 推し, their numbers, and a QR code (SVG) of their profile URL.
     *
     * @return array<string, mixed>
     */
    public function card(): array
    {
        return $this->expectArray($this->json(fn () => $this->authorized()->get('/api/v1/me/card')), 'card');
    }

    /**
     * The next episode of each airing series the fan watches or plans to, soonest first, with
     * when it's expected (Unix seconds). For the episode-day reminders.
     *
     * @return list<array{series: array{slug: string, title: string}, number: int, expected_at: int}>
     */
    public function upcoming(): array
    {
        $upcoming = [];

        foreach ($this->records($this->json(fn () => $this->authorized()->get('/api/v1/me/upcoming')), 'upcoming') as $item) {
            $series = is_array($item['series'] ?? null) ? $item['series'] : [];

            if (! is_string($series['slug'] ?? null) || ! is_numeric($item['number'] ?? null) || ! is_numeric($item['expected_at'] ?? null)) {
                continue;
            }

            $upcoming[] = [
                'series' => ['slug' => $series['slug'], 'title' => (string) ($series['title'] ?? $series['slug'])],
                'number' => (int) $item['number'],
                'expected_at' => (int) $item['expected_at'],
            ];
        }

        return $upcoming;
    }

    /**
     * What the home screen shows, in one request: today's featured series, where the fan left
     * off, the rails everyone sees, their 推し, and the characters whose birthday it is in Japan.
     *
     * @return array{featured: array{series: array<string, mixed>, synopsis: string|null, synopsis_url: string|null}|null, continuing: list<array{series: array<string, mixed>, progress: int}>, popular: list<array<string, mixed>>, airing: list<array<string, mixed>>, top_rated: list<array<string, mixed>>, oshi: array<string, mixed>|null, born_today: list<array<string, mixed>>}
     */
    public function discover(): array
    {
        $body = $this->json(fn () => $this->authorized()->get('/api/v1/discover'));
        $featured = is_array($body['featured'] ?? null) ? $body['featured'] : null;

        return [
            'featured' => $featured === null ? null : [
                'series' => $this->expectArray($featured, 'series'),
                'synopsis' => $this->stringOrNull($featured, 'synopsis'),
                'synopsis_url' => $this->stringOrNull($featured, 'synopsis_url'),
            ],
            'continuing' => array_map(fn (array $item) => [
                'series' => $this->expectArray($item, 'series'),
                'progress' => (int) ($item['progress'] ?? 0),
            ], $this->records($body, 'continuing')),
            'popular' => $this->records($body, 'popular'),
            'airing' => $this->records($body, 'airing'),
            'top_rated' => $this->records($body, 'top_rated'),
            'oshi' => is_array($body['oshi'] ?? null) ? $body['oshi'] : null,
            'born_today' => $this->records($body, 'born_today'),
        ];
    }

    /**
     * Adds the series to the fan's watchlist or changes their entry. An unknown status is an
     * InvalidInput with a "status" error.
     *
     * @return array<string, mixed> The saved entry.
     */
    public function saveWatchlistEntry(string $slug, string $status, int $progress, ?int $score): array
    {
        $body = $this->json(fn () => $this->authorized()->put($this->seriesPath($slug, 'watchlist'), [
            'status' => $status,
            'progress' => $progress,
            'score' => $score,
        ]));

        return $this->expectArray($body, 'entry');
    }

    /**
     * Records that the fan has seen episode $number. Progress never moves back; a number past
     * the last episode is a NotFound.
     *
     * @return array<string, mixed> The saved entry.
     */
    public function markWatched(string $slug, int $number): array
    {
        $body = $this->json(fn () => $this->authorized()->post($this->seriesPath($slug, "episodes/{$number}/watched")));

        return $this->expectArray($body, 'entry');
    }

    /**
     * One page of $handle's posts, newest first. Spoilers the fan hasn't reached arrive covered:
     * without their text or pictures.
     *
     * @return array{posts: list<array<string, mixed>>, next: int|null}
     */
    public function userPosts(string $handle, ?int $before = null): array
    {
        return $this->feed(fn () => $this->authorized()->get(
            $this->userPath($handle, 'posts'),
            array_filter(['before' => $before]),
        ));
    }

    /**
     * One page of the posts about an episode, newest first, covered the same way.
     *
     * @return array{posts: list<array<string, mixed>>, next: int|null}
     */
    public function episodePosts(string $slug, int $number, ?int $before = null): array
    {
        return $this->feed(fn () => $this->authorized()->get(
            $this->seriesPath($slug, "episodes/{$number}/posts"),
            array_filter(['before' => $before]),
        ));
    }

    /**
     * One post. $reveal uncovers a spoiler the fan chose to read anyway.
     *
     * @return array<string, mixed>
     */
    public function post(int $id, bool $reveal = false): array
    {
        return $this->postRecord($this->json(fn () => $this->authorized()->get("/api/v1/posts/{$id}", array_filter(['show' => $reveal ? '1' : null]))));
    }

    /**
     * Publishes a post. Pictures go up as they are; the server re-encodes them, which strips
     * their location. A rejected field (an unreadable picture, an episode that doesn't exist)
     * is an InvalidInput naming it.
     *
     * @param  list<UploadedFile>  $photos
     * @param  list<string>  $alts
     * @return array<string, mixed> The new post.
     */
    public function publish(string $body, array $photos, array $alts, ?string $series, ?int $episode, bool $spoiler): array
    {
        $parts = [['name' => 'body', 'contents' => $body]];

        foreach ($photos as $index => $photo) {
            $parts[] = ['name' => 'photos[]', 'contents' => fopen($photo->getRealPath(), 'r'), 'filename' => 'picture-'.($index + 1)];
            $parts[] = ['name' => 'alts[]', 'contents' => $alts[$index] ?? ''];
        }
        if ($series !== null) {
            $parts[] = ['name' => 'series', 'contents' => $series];
        }
        if ($series !== null && $episode !== null) {
            $parts[] = ['name' => 'episode', 'contents' => (string) $episode];
        }
        if ($spoiler) {
            $parts[] = ['name' => 'spoiler', 'contents' => '1'];
        }

        return $this->postRecord($this->json(fn () => $this->authorized()->asMultipart()->post('/api/v1/posts', $parts)));
    }

    public function deletePost(int $id): void
    {
        $this->send(fn () => $this->authorized()->delete("/api/v1/posts/{$id}"));
    }

    /**
     * @param  Closure(): Response  $call
     * @return array{posts: list<array<string, mixed>>, next: int|null}
     */
    private function feed(Closure $call): array
    {
        $body = $this->json($call);

        return [
            'posts' => array_map(fn (array $post) => $this->postRecord($post), $this->records($body, 'posts')),
            'next' => is_int($body['next'] ?? null) ? $body['next'] : null,
        ];
    }

    /**
     * A post with its author's avatar and its pictures on the API's host, like person() does.
     *
     * @param  array<string, mixed>  $post
     * @return array<string, mixed>
     */
    private function postRecord(array $post): array
    {
        if (! is_int($post['id'] ?? null)) {
            throw new ApiFailed('bad_payload', 200);
        }

        $post['author'] = $this->person(is_array($post['author'] ?? null) ? $post['author'] : []);
        $post['pictures'] = array_values(array_map(function ($picture) {
            $picture = is_array($picture) ? $picture : [];
            if (is_string($picture['url'] ?? null) && str_starts_with($picture['url'], '/')) {
                $picture['url'] = $this->baseUrl().$picture['url'];
            }

            return $picture;
        }, is_array($post['pictures'] ?? null) ? $post['pictures'] : []));

        return $post;
    }

    /**
     * @param  'followers'|'following'  $direction
     * @return array{data: list<array<string, mixed>>, next: string|null}
     */
    private function connections(string $handle, string $direction, ?string $before): array
    {
        $body = $this->json(fn () => $this->authorized()->get(
            $this->userPath($handle, $direction),
            array_filter(['before' => $before]),
        ));

        return [
            'data' => array_values(array_map(
                fn ($person) => $this->person(is_array($person) ? $person : []),
                $this->expectArray($body, 'data'),
            )),
            'next' => is_string($body['next'] ?? null) ? $body['next'] : null,
        ];
    }

    private function request(): PendingRequest
    {
        $ca = config('koma.api.ca');

        // Guzzle throws on a CA path that isn't there. On a device that's the usual case
        // when the Mac's Herd CA path was left in .env, so say that instead of crashing.
        if (is_string($ca) && ! is_file($ca)) {
            throw new Unreachable('ca_missing');
        }

        return Http::baseUrl($this->baseUrl())
            ->acceptJson()
            ->timeout(config('koma.api.timeout'))
            ->withOptions(['verify' => $ca]);
    }

    private function authorized(?string $token = null): PendingRequest
    {
        $token ??= $this->tokens->get();

        if ($token === null) {
            throw new Unauthenticated;
        }

        return $this->request()->withToken($token);
    }

    /**
     * @param  Closure(): Response  $call
     */
    private function send(Closure $call): Response
    {
        try {
            $response = $call();
        } catch (ConnectionException) {
            throw new Unreachable;
        }

        if ($response->successful()) {
            return $response;
        }

        throw match ($response->status()) {
            401 => new Unauthenticated,
            404 => new NotFound,
            422 => new InvalidInput(
                (string) ($response->json('message') ?? 'The API rejected the request.'),
                $this->fieldErrors($response->json('errors')),
            ),
            429 => new TooManyAttempts(is_numeric($response->header('Retry-After')) ? (int) $response->header('Retry-After') : null),
            default => new ApiFailed('http_error', $response->status()),
        };
    }

    /**
     * @param  Closure(): Response  $call
     * @return array<string, mixed>
     */
    private function json(Closure $call): array
    {
        $response = $this->send($call);
        $body = $response->json();

        if (! is_array($body)) {
            throw new ApiFailed('bad_payload', $response->status());
        }

        return $body;
    }

    /**
     * @param  array<string, mixed>  $body
     * @return array<mixed>
     */
    private function expectArray(array $body, string $key): array
    {
        if (! is_array($body[$key] ?? null)) {
            throw new ApiFailed('bad_payload', 200);
        }

        return $body[$key];
    }

    /**
     * The objects in a list, such as the series cards in a rail. Anything else in it is dropped.
     *
     * @param  array<string, mixed>  $body
     * @return list<array<string, mixed>>
     */
    private function records(array $body, string $key): array
    {
        return array_values(array_filter($this->expectArray($body, $key), 'is_array'));
    }

    /**
     * @param  array<string, mixed>  $body
     */
    private function stringOrNull(array $body, string $key): ?string
    {
        return is_string($body[$key] ?? null) ? $body[$key] : null;
    }

    /**
     * The API sends image paths such as "/storage/avatars/1-ab.jpg". The web view isn't on the
     * API's host, so make them absolute.
     *
     * @param  array<mixed>  $person
     * @return array<string, mixed>
     */
    private function person(array $person): array
    {
        foreach (['avatar_url', 'cover_url'] as $key) {
            if (is_string($person[$key] ?? null) && str_starts_with($person[$key], '/')) {
                $person[$key] = $this->baseUrl().$person[$key];
            }
        }

        return $person;
    }

    /**
     * @return array<string, list<string>>
     */
    private function fieldErrors(mixed $errors): array
    {
        if (! is_array($errors)) {
            return [];
        }

        $fields = [];

        foreach ($errors as $field => $messages) {
            $fields[(string) $field] = array_values(array_filter((array) $messages, 'is_string'));
        }

        return $fields;
    }

    private function userPath(string $handle, ?string $sub = null): string
    {
        return '/api/v1/users/'.rawurlencode($handle).($sub ? "/{$sub}" : '');
    }

    private function seriesPath(string $slug, ?string $sub = null): string
    {
        return '/api/v1/series/'.rawurlencode($slug).($sub ? "/{$sub}" : '');
    }

    private function characterPath(string $slug, ?string $sub = null): string
    {
        return '/api/v1/characters/'.rawurlencode($slug).($sub ? "/{$sub}" : '');
    }

    /**
     * @param  Closure(): Response  $call
     * @return array{character: array<string, mixed>, bonds: array<string, mixed>}
     */
    private function bonds(Closure $call): array
    {
        $body = $this->json($call);

        return ['character' => $this->expectArray($body, 'character'), 'bonds' => $this->expectArray($body, 'bonds')];
    }

    private function baseUrl(): string
    {
        return rtrim((string) config('koma.api.url'), '/');
    }

    /**
     * @return array{online: false, url: string, reason: string, status: int|null}
     */
    private function offline(string $url, string $reason, ?int $status = null): array
    {
        return ['online' => false, 'url' => $url, 'reason' => $reason, 'status' => $status];
    }
}
