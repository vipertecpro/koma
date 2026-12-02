<?php

namespace Tests\Feature;

use Illuminate\Http\Client\Request;
use Illuminate\Support\Facades\Http;
use Inertia\Testing\AssertableInertia as Assert;
use Tests\TestCase;

class ProfileTest extends TestCase
{
    public function test_a_fans_profile_shows_whether_you_follow_them(): void
    {
        Http::fake([
            ...$this->noPosts(),
            'api.koma.example/api/v1/users/hikari' => Http::response(['profile' => $this->apiProfile(), 'following' => true]),
        ]);

        $this->signIn('koma_mine')
            ->get('/@hikari')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('Profile')
                ->where('following', true)
                ->where('profile.name', 'Hikari Sato')
                ->where('profile.avatar_url', 'https://api.koma.example/storage/avatars/12-hikari.jpg')
                ->where('profile.cover_url', 'https://api.koma.example/storage/covers/12-hikari.jpg')
                ->where('profile.favourite_genres', ['Mecha', 'Slice of life'])
            );

        Http::assertSent(fn (Request $request) => $request->hasHeader('Authorization', 'Bearer koma_mine'));
    }

    public function test_your_own_handle_opens_me(): void
    {
        Http::fake();

        $this->signIn()
            ->withSession(['koma.handle' => 'mika'])
            ->get('/@mika')
            ->assertRedirect('/me');

        Http::assertNothingSent();
    }

    public function test_an_unknown_or_banned_fan_is_a_404(): void
    {
        Http::fake(['api.koma.example/api/v1/users/nobody' => Http::response(['message' => 'Not Found'], 404)]);

        $this->signIn()
            ->get('/@nobody')
            ->assertNotFound()
            ->assertInertia(fn (Assert $page) => $page
                ->component('NotFound')
                ->where('handle', 'nobody')
            );
    }

    public function test_follow(): void
    {
        Http::fake(['api.koma.example/api/v1/users/hikari/follow' => Http::response(['following' => true])]);

        $this->signIn('koma_mine')
            ->from('/@hikari')
            ->post('/@hikari/follow')
            ->assertRedirect('/@hikari');

        Http::assertSent(fn (Request $request) => $request->method() === 'POST'
            && $request->url() === 'https://api.koma.example/api/v1/users/hikari/follow'
            && $request->hasHeader('Authorization', 'Bearer koma_mine'));
    }

    public function test_unfollow(): void
    {
        Http::fake(['api.koma.example/api/v1/users/hikari/follow' => Http::response(['following' => false])]);

        $this->signIn('koma_mine')
            ->from('/@hikari')
            ->delete('/@hikari/follow')
            ->assertRedirect('/@hikari');

        Http::assertSent(fn (Request $request) => $request->method() === 'DELETE'
            && $request->url() === 'https://api.koma.example/api/v1/users/hikari/follow'
            && $request->hasHeader('Authorization', 'Bearer koma_mine'));
    }

    public function test_following_with_a_revoked_token_sends_the_fan_to_sign_in(): void
    {
        Http::fake(['api.koma.example/api/v1/users/hikari/follow' => Http::response(['message' => 'Unauthenticated.'], 401)]);

        $this->signIn()
            ->from('/@hikari')
            ->post('/@hikari/follow')
            ->assertRedirect('/login');

        $this->assertNull($this->tokens->get());
    }

    public function test_following_while_offline_goes_back_with_a_note(): void
    {
        Http::fake(['api.koma.example/*' => Http::failedConnection()]);

        $this->signIn()
            ->from('/@hikari')
            ->post('/@hikari/follow')
            ->assertRedirect('/@hikari')
            ->assertSessionHas('status', "Can't reach Koma's server. Check your connection and try again.");
    }

    public function test_followers_lists_the_newest_page_and_the_cursor_for_older(): void
    {
        Http::fake([
            'api.koma.example/api/v1/users/hikari/followers*' => Http::response([
                'data' => [$this->apiPerson(3, 'ren'), $this->apiPerson(2, 'aoi')],
                'next' => '2026-11-30T10:00:00Z|2',
            ]),
        ]);

        $this->signIn()
            ->get('/@hikari/followers')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('Connections')
                ->where('handle', 'hikari')
                ->where('direction', 'followers')
                ->has('people', 2)
                ->where('people.0.handle', 'ren')
                ->where('next', '2026-11-30T10:00:00Z|2')
            );

        Http::assertSent(fn (Request $request) => $request->url() === 'https://api.koma.example/api/v1/users/hikari/followers');
    }

    public function test_older_passes_the_cursor_to_the_api(): void
    {
        Http::fake([
            'api.koma.example/api/v1/users/hikari/following*' => Http::response([
                'data' => [$this->apiPerson(1, 'sora')],
                'next' => null,
            ]),
        ]);

        $this->signIn()
            ->get('/@hikari/following?before='.urlencode('2026-11-30T10:00:00Z|2'))
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('Connections')
                ->where('direction', 'following')
                ->has('people', 1)
                ->where('next', null)
            );

        Http::assertSent(fn (Request $request) => str_starts_with($request->url(), 'https://api.koma.example/api/v1/users/hikari/following?')
            && $request['before'] === '2026-11-30T10:00:00Z|2');
    }

    public function test_lists_of_an_unknown_fan_are_a_404(): void
    {
        Http::fake(['api.koma.example/*' => Http::response(['message' => 'Not Found'], 404)]);

        $this->signIn()->get('/@nobody/following')->assertNotFound();
    }

    public function test_profiles_and_lists_need_an_account(): void
    {
        Http::fake();

        $this->get('/@hikari')->assertRedirect('/login');
        $this->get('/@hikari/followers')->assertRedirect('/login');
        $this->post('/@hikari/follow')->assertRedirect('/login');

        Http::assertNothingSent();
    }
}
