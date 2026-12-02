<?php

namespace Tests\Feature;

use Illuminate\Http\Client\Request;
use Illuminate\Http\UploadedFile;
use Illuminate\Support\Facades\Http;
use Inertia\Testing\AssertableInertia as Assert;
use Tests\TestCase;

class PostTest extends TestCase
{
    public function test_an_episode_lists_its_posts_with_pictures_on_the_api_host(): void
    {
        Http::fake([
            'api.koma.example/api/v1/series/starlight-relay/episodes/2/posts*' => Http::response([
                'posts' => [$this->apiPost(7, covered: false), $this->apiPost(6, covered: true)],
                'next' => 5,
            ]),
            'api.koma.example/api/v1/series/starlight-relay' => Http::response($this->detail()),
        ]);

        $this->signIn()
            ->get('/series/starlight-relay/episodes/2')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('series/Episode')
                ->where('posts.0.id', 7)
                ->where('posts.0.pictures.0.url', 'https://api.koma.example/storage/posts/abc.jpg')
                ->where('posts.0.author.avatar_url', 'https://api.koma.example/storage/avatars/12-hikari.jpg')
                ->where('posts.1.covered', true)
                ->where('posts.1.body', null)
                ->where('older', 5)
            );
    }

    public function test_the_composer_sends_words_pictures_and_the_episode_to_the_api(): void
    {
        Http::fake([
            'api.koma.example/api/v1/posts' => Http::response($this->apiPost(9, covered: false)),
        ]);

        $this->signIn('koma_mine')
            ->post('/posts', [
                'body' => 'That ending!',
                'photos' => [UploadedFile::fake()->image('sketch.png', 400, 300)],
                'alts' => ['A sketch'],
                'series' => 'starlight-relay',
                'episode' => 2,
                'spoiler' => '1',
            ])
            ->assertRedirect('/p/9');

        Http::assertSent(function (Request $request) {
            $parts = collect($request->data())->keyBy('name');

            return $request->url() === 'https://api.koma.example/api/v1/posts'
                && $request->isMultipart()
                && $request->hasHeader('Authorization', 'Bearer koma_mine')
                && $parts['body']['contents'] === 'That ending!'
                && $parts['alts[]']['contents'] === 'A sketch'
                && $parts['episode']['contents'] === '2'
                && $parts['spoiler']['contents'] === '1'
                && $parts->has('photos[]');
        });
    }

    public function test_the_apis_reason_for_refusing_a_post_comes_back_to_the_composer(): void
    {
        Http::fake([
            'api.koma.example/api/v1/posts' => Http::response([
                'message' => 'Invalid',
                'errors' => ['episode' => ['Starlight Relay has no episode 40 yet.']],
            ], 422),
        ]);

        $this->signIn()
            ->from('/create')
            ->post('/posts', ['body' => 'Hi', 'series' => 'starlight-relay', 'episode' => 40])
            ->assertRedirect('/create')
            ->assertSessionHasErrors(['episode']);
    }

    public function test_show_anyway_asks_the_api_to_uncover_the_post(): void
    {
        Http::fake([
            'api.koma.example/api/v1/posts/6*' => Http::response($this->apiPost(6, covered: false)),
        ]);

        $this->signIn()
            ->get('/p/6?show=1')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page->component('posts/Show')->where('post.id', 6));

        Http::assertSent(fn (Request $request) => $request->url() === 'https://api.koma.example/api/v1/posts/6?show=1');
    }

    public function test_deleting_a_post_goes_back_to_me(): void
    {
        Http::fake([
            'api.koma.example/api/v1/posts/9' => Http::response(['deleted' => true]),
        ]);

        $this->signIn()->delete('/p/9')->assertRedirect('/me');

        Http::assertSent(fn (Request $request) => $request->method() === 'DELETE'
            && $request->url() === 'https://api.koma.example/api/v1/posts/9');
    }

    /** @return array<string, mixed> */
    private function apiPost(int $id, bool $covered): array
    {
        return [
            'id' => $id,
            'author' => ['name' => 'Hikari Sato', 'handle' => 'hikari', 'avatar_url' => '/storage/avatars/12-hikari.jpg', 'verified' => false],
            'body' => $covered ? null : 'That ending!',
            'pictures' => $covered ? [] : [['url' => '/storage/posts/abc.jpg', 'width' => 400, 'height' => 300, 'alt' => 'A sketch', 'colour' => '#336699']],
            'pictures_count' => 1,
            'series' => ['slug' => 'starlight-relay', 'title' => 'Starlight Relay', 'theme_colour' => '#3366cc'],
            'episode' => 2,
            'spoiler' => true,
            'covered' => $covered,
            'posted_at' => '2026-12-03T10:00:00Z',
            'is_own' => false,
            'removed' => null,
        ];
    }

    /** @return array<string, mixed> */
    private function detail(): array
    {
        return [
            'series' => ['id' => 1, 'slug' => 'starlight-relay', 'title' => 'Starlight Relay', 'episodes_count' => 3, 'theme_colour' => '#3366cc', 'cover_url' => null],
            'synopsis' => null,
            'synopsis_url' => null,
            'tags' => [],
            'cast' => [],
            'episodes' => [
                ['number' => 1, 'title' => 'Episode 1', 'aired' => '1 Jan 2026', 'duration_minutes' => 24],
                ['number' => 2, 'title' => 'Episode 2', 'aired' => '8 Jan 2026', 'duration_minutes' => 24],
                ['number' => 3, 'title' => 'Episode 3', 'aired' => '15 Jan 2026', 'duration_minutes' => 24],
            ],
            'entry' => null,
            'covered' => [2, 3],
            'places' => [],
        ];
    }
}
