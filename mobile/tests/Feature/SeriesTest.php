<?php

namespace Tests\Feature;

use Illuminate\Http\Client\Request;
use Illuminate\Support\Facades\Http;
use Inertia\Testing\AssertableInertia as Assert;
use Tests\TestCase;

class SeriesTest extends TestCase
{
    public function test_the_series_list_shows_a_page_of_the_catalogue(): void
    {
        Http::fake([
            'api.koma.example/api/v1/series*' => Http::response([
                'data' => [$this->card(1, 'starlight-relay'), $this->card(2, 'paper-lantern-club')],
                'page' => 1,
                'has_more' => true,
            ]),
        ]);

        $this->signIn('koma_mine')
            ->get('/series')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('series/Index')
                ->where('q', '')
                ->has('series', 2)
                ->where('series.0.slug', 'starlight-relay')
                ->where('page', 1)
                ->where('hasMore', true)
            );

        Http::assertSent(fn (Request $request) => $request->url() === 'https://api.koma.example/api/v1/series'
            && $request->hasHeader('Authorization', 'Bearer koma_mine'));
    }

    public function test_search_and_paging_are_passed_to_the_api(): void
    {
        Http::fake([
            'api.koma.example/api/v1/series*' => Http::response([
                'data' => [$this->card(30, 'starlight-relay-zero')],
                'page' => 2,
                'has_more' => false,
            ]),
        ]);

        $this->signIn()
            ->get('/series?q=+starlight+&page=2')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->where('q', 'starlight')
                ->where('page', 2)
                ->where('hasMore', false)
            );

        Http::assertSent(fn (Request $request) => $request->url() === 'https://api.koma.example/api/v1/series?q=starlight&page=2');
    }

    public function test_a_series_shows_its_episodes_your_entry_and_what_is_shielded(): void
    {
        Http::fake([
            'api.koma.example/api/v1/series/starlight-relay' => Http::response($this->detail(
                entry: ['series_id' => 1, 'status' => 'watching', 'progress' => 1, 'score' => 8],
                covered: [3],
            )),
        ]);

        $this->signIn()
            ->get('/series/starlight-relay')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('series/Show')
                ->where('series.title', 'Starlight Relay')
                ->where('synopsis', 'Four couriers race a comet across a drowned city.')
                ->has('episodes', 3)
                ->where('entry.progress', 1)
                ->where('entry.score', 8)
                ->where('covered', [3])
                ->where('tags', ['racing', 'found family'])
                ->where('cast.0.slug', 'mio-arata')
            );
    }

    public function test_an_unknown_series_is_a_404(): void
    {
        Http::fake(['api.koma.example/api/v1/series/nope' => Http::response(['message' => 'Not Found'], 404)]);

        $this->signIn()
            ->get('/series/nope')
            ->assertNotFound()
            ->assertInertia(fn (Assert $page) => $page->component('NotFound'));
    }

    public function test_the_watchlist_entry_is_saved_through_the_api(): void
    {
        Http::fake([
            'api.koma.example/api/v1/series/starlight-relay/watchlist' => Http::response([
                'entry' => ['series_id' => 1, 'status' => 'watching', 'progress' => 2, 'score' => 9],
            ]),
        ]);

        $this->signIn('koma_mine')
            ->from('/series/starlight-relay')
            ->put('/series/starlight-relay/watchlist', ['status' => 'watching', 'progress' => 2, 'score' => 9])
            ->assertRedirect('/series/starlight-relay')
            ->assertSessionHasNoErrors();

        Http::assertSent(fn (Request $request) => $request->method() === 'PUT'
            && $request->url() === 'https://api.koma.example/api/v1/series/starlight-relay/watchlist'
            && $request->hasHeader('Authorization', 'Bearer koma_mine')
            && $request->data() === ['status' => 'watching', 'progress' => 2, 'score' => 9]);
    }

    public function test_clearing_the_score_sends_null(): void
    {
        Http::fake([
            'api.koma.example/api/v1/series/starlight-relay/watchlist' => Http::response([
                'entry' => ['series_id' => 1, 'status' => 'paused', 'progress' => 0, 'score' => null],
            ]),
        ]);

        $this->signIn()
            ->from('/series/starlight-relay')
            ->put('/series/starlight-relay/watchlist', ['status' => 'paused', 'progress' => 0, 'score' => null])
            ->assertRedirect('/series/starlight-relay');

        Http::assertSent(fn (Request $request) => $request->data() === ['status' => 'paused', 'progress' => 0, 'score' => null]);
    }

    public function test_a_status_the_api_rejects_comes_back_as_a_field_error(): void
    {
        Http::fake([
            'api.koma.example/api/v1/series/starlight-relay/watchlist' => Http::response([
                'message' => 'Choose watching, completed, planned, paused or dropped.',
                'errors' => ['status' => ['Choose watching, completed, planned, paused or dropped.']],
            ], 422),
        ]);

        $this->signIn()
            ->from('/series/starlight-relay')
            ->put('/series/starlight-relay/watchlist', ['status' => 'binging', 'progress' => 0])
            ->assertRedirect('/series/starlight-relay')
            ->assertSessionHasErrors(['status' => 'Choose watching, completed, planned, paused or dropped.']);
    }

    public function test_the_watchlist_form_is_checked_before_calling_the_api(): void
    {
        Http::fake();

        $this->signIn()
            ->from('/series/starlight-relay')
            ->put('/series/starlight-relay/watchlist', ['status' => '', 'progress' => -1, 'score' => 11])
            ->assertSessionHasErrors(['status', 'progress', 'score']);

        Http::assertNothingSent();
    }

    public function test_a_covered_episode_keeps_its_discussion_shielded(): void
    {
        Http::fake([
            ...$this->noPosts(),
            'api.koma.example/api/v1/series/starlight-relay' => Http::response($this->detail(
                entry: ['series_id' => 1, 'status' => 'watching', 'progress' => 1, 'score' => null],
                covered: [2, 3],
            )),
        ]);

        $this->signIn()
            ->get('/series/starlight-relay/episodes/2')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('series/Episode')
                ->where('episode.number', 2)
                ->where('episode.title', 'The Second Leg')
                ->where('covered', true)
                ->where('watched', false)
                ->where('previous', 1)
                ->where('next', 3)
            );
    }

    public function test_a_watched_episode_is_not_shielded(): void
    {
        Http::fake([
            ...$this->noPosts(),
            'api.koma.example/api/v1/series/starlight-relay' => Http::response($this->detail(
                entry: ['series_id' => 1, 'status' => 'watching', 'progress' => 1, 'score' => null],
                covered: [2, 3],
            )),
        ]);

        $this->signIn()
            ->get('/series/starlight-relay/episodes/1')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->where('covered', false)
                ->where('watched', true)
                ->where('previous', null)
                ->where('next', 2)
            );
    }

    public function test_an_episode_the_series_does_not_have_is_a_404(): void
    {
        Http::fake(['api.koma.example/api/v1/series/starlight-relay' => Http::response($this->detail())]);

        $this->signIn()->get('/series/starlight-relay/episodes/9')->assertNotFound();
    }

    public function test_ive_watched_it_marks_the_episode_and_goes_back(): void
    {
        Http::fake([
            'api.koma.example/api/v1/series/starlight-relay/episodes/2/watched' => Http::response([
                'entry' => ['series_id' => 1, 'status' => 'watching', 'progress' => 2, 'score' => null],
            ]),
        ]);

        $this->signIn('koma_mine')
            ->from('/series/starlight-relay/episodes/2')
            ->post('/series/starlight-relay/episodes/2/watched')
            ->assertRedirect('/series/starlight-relay/episodes/2');

        Http::assertSent(fn (Request $request) => $request->method() === 'POST'
            && $request->url() === 'https://api.koma.example/api/v1/series/starlight-relay/episodes/2/watched'
            && $request->hasHeader('Authorization', 'Bearer koma_mine'));
    }

    public function test_marking_an_episode_past_the_end_is_a_404(): void
    {
        Http::fake([
            'api.koma.example/api/v1/series/starlight-relay/episodes/99/watched' => Http::response(['message' => 'Not Found'], 404),
        ]);

        $this->signIn()->post('/series/starlight-relay/episodes/99/watched')->assertNotFound();
    }

    public function test_a_character_shows_where_they_appear_and_who_with(): void
    {
        Http::fake([
            'api.koma.example/api/v1/characters/mio-arata' => Http::response([
                'character' => $this->character('mio-arata', 'Mio Arata') + [
                    'summary' => 'anchor runner of the relay team',
                    'biography' => null,
                    'biography_url' => null,
                    'gender' => 'Female',
                    'affiliation' => null,
                    'voices' => ['Aoi Sato'],
                    'wikidata_id' => null,
                ],
                'appearances' => [$this->card(1, 'starlight-relay')],
                'costars' => [$this->character('ren-kudo', 'Ren Kudo')],
                'bonds' => ['birthday' => null, 'oshi_count' => 0, 'is_oshi' => false, 'oshi_since' => null, 'wishes' => null],
            ]),
        ]);

        $this->signIn('koma_mine')
            ->get('/characters/mio-arata')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('characters/Show')
                ->where('character.name', 'Mio Arata')
                ->where('appearances.0.slug', 'starlight-relay')
                ->where('costars.0.slug', 'ren-kudo')
            );

        Http::assertSent(fn (Request $request) => $request->url() === 'https://api.koma.example/api/v1/characters/mio-arata'
            && $request->hasHeader('Authorization', 'Bearer koma_mine'));
    }

    public function test_an_unknown_character_is_a_404(): void
    {
        Http::fake(['api.koma.example/api/v1/characters/*' => Http::response(['message' => 'Not found.'], 404)]);

        $this->signIn()->get('/characters/nobody')->assertNotFound();
    }

    public function test_series_screens_need_an_account(): void
    {
        Http::fake();

        $this->get('/series')->assertRedirect('/login');
        $this->get('/series/starlight-relay')->assertRedirect('/login');
        $this->get('/series/starlight-relay/episodes/1')->assertRedirect('/login');
        $this->put('/series/starlight-relay/watchlist', ['status' => 'watching', 'progress' => 0])->assertRedirect('/login');
        $this->post('/series/starlight-relay/episodes/1/watched')->assertRedirect('/login');

        Http::assertNothingSent();
    }

    public function test_a_revoked_token_on_a_series_screen_sends_the_fan_to_sign_in(): void
    {
        Http::fake(['api.koma.example/*' => Http::response(['message' => 'Unauthenticated.'], 401)]);

        $this->signIn()->get('/series')->assertRedirect('/login');

        $this->assertNull($this->tokens->get());
    }

    /**
     * A SeriesCard as the API sends it. The series are invented, like all of Koma's catalogue.
     *
     * @return array<string, mixed>
     */
    private function card(int $id, string $slug): array
    {
        return [
            'id' => $id,
            'slug' => $slug,
            'title' => str($slug)->replace('-', ' ')->title()->toString(),
            'title_native' => null,
            'format' => 'tv',
            'status' => 'airing',
            'season' => 'fall',
            'year' => 2026,
            'studio' => 'Studio Kumo',
            'genres' => ['Sports', 'Drama'],
            'episodes_count' => 3,
            'watchers_count' => 2400,
        ];
    }

    /**
     * A CharacterCard as the API sends it.
     *
     * @return array<string, mixed>
     */
    private function character(string $slug, string $name): array
    {
        return [
            'slug' => $slug,
            'name' => $name,
            'name_native' => '新田澪',
            'kind' => 'Human',
            'image_url' => null,
        ];
    }

    /**
     * GET /api/v1/series/starlight-relay as the API answers it.
     *
     * @param  array<string, mixed>|null  $entry
     * @param  list<int>  $covered
     * @return array<string, mixed>
     */
    private function detail(?array $entry = null, array $covered = []): array
    {
        return [
            'series' => $this->card(1, 'starlight-relay'),
            'synopsis' => 'Four couriers race a comet across a drowned city.',
            'synopsis_url' => null,
            'tags' => ['racing', 'found family'],
            'cast' => [$this->character('mio-arata', 'Mio Arata')],
            'episodes' => [
                ['number' => 1, 'title' => 'The Starting Gun', 'aired' => '2 Oct 2026', 'duration_minutes' => 24],
                ['number' => 2, 'title' => 'The Second Leg', 'aired' => '9 Oct 2026', 'duration_minutes' => 24],
                ['number' => 3, 'title' => 'Baton Pass', 'aired' => null, 'duration_minutes' => 24],
            ],
            'entry' => $entry,
            'covered' => $covered,
            'places' => [
                ['id' => 5, 'name' => 'Suga Shrine', 'name_native' => '須賀神社', 'latitude' => 35.6857, 'longitude' => 139.7224, 'stamps_count' => 3, 'stamped' => false],
            ],
        ];
    }
}
