<?php

namespace Tests\Feature;

use Illuminate\Http\Client\Request;
use Illuminate\Support\Facades\Http;
use Inertia\Testing\AssertableInertia as Assert;
use Tests\TestCase;

class AccountTest extends TestCase
{
    public function test_guests_are_sent_to_sign_in(): void
    {
        Http::fake();

        $this->get('/me')->assertRedirect('/login');

        Http::assertNothingSent();
    }

    public function test_me_shows_the_signed_in_fans_profile(): void
    {
        Http::fake([
            ...$this->noPosts(),
            'api.koma.example/api/v1/me' => Http::response([
                'me' => $this->apiMe(),
                'profile' => $this->apiProfile([
                    'id' => 7,
                    'name' => 'Mika Hoshino',
                    'handle' => 'mika',
                    'avatar_url' => '/storage/avatars/7-mika.jpg',
                    'cover_url' => null,
                ]),
            ]),
        ]);

        $this->signIn('koma_mine')
            ->get('/me')
            ->assertOk()
            ->assertSessionHas('koma.handle', 'mika')
            ->assertInertia(fn (Assert $page) => $page
                ->component('Me')
                ->where('me.email', 'mika@koma.example')
                ->where('me.avatar_url', 'https://api.koma.example/storage/avatars/7-mika.jpg')
                ->where('profile.handle', 'mika')
                ->where('profile.followers_count', 1520)
                ->where('profile.avatar_url', 'https://api.koma.example/storage/avatars/7-mika.jpg')
                ->where('profile.cover_url', null)
            );

        Http::assertSent(fn (Request $request) => $request->url() === 'https://api.koma.example/api/v1/me'
            && $request->hasHeader('Authorization', 'Bearer koma_mine'));
    }

    public function test_a_401_forgets_the_token_and_sends_the_fan_to_sign_in(): void
    {
        Http::fake(['api.koma.example/api/v1/me' => Http::response(['message' => 'Unauthenticated.'], 401)]);

        $this->signIn()
            ->get('/me')
            ->assertRedirect('/login')
            ->assertSessionHas('status', 'You were signed out. Sign in again to carry on.');

        $this->assertNull($this->tokens->get());
        $this->get('/login')->assertOk();
    }

    public function test_me_shows_the_offline_screen_when_the_api_cannot_be_reached(): void
    {
        Http::fake(['api.koma.example/*' => Http::failedConnection()]);

        $this->signIn()
            ->get('/me')
            ->assertStatus(503)
            ->assertInertia(fn (Assert $page) => $page
                ->component('Offline')
                ->where('reason', 'unreachable')
            );

        $this->assertNotNull($this->tokens->get());
    }

    public function test_signing_out_revokes_the_token_on_the_server_and_on_the_device(): void
    {
        Http::fake(['api.koma.example/api/v1/tokens/current' => Http::response(null, 204)]);

        $this->signIn('koma_mine')
            ->post('/logout')
            ->assertRedirect('/login')
            ->assertSessionHas('status', 'Signed out. See you soon!');

        $this->assertNull($this->tokens->get());
        Http::assertSent(fn (Request $request) => $request->method() === 'DELETE'
            && $request->url() === 'https://api.koma.example/api/v1/tokens/current'
            && $request->hasHeader('Authorization', 'Bearer koma_mine'));
    }

    public function test_signing_out_while_offline_still_forgets_the_token(): void
    {
        Http::fake(['api.koma.example/*' => Http::failedConnection()]);

        $this->signIn()->post('/logout')->assertRedirect('/login');

        $this->assertNull($this->tokens->get());
    }

    public function test_home_greets_a_signed_in_fan(): void
    {
        Http::fake([
            'api.koma.example/api/v1/meta' => Http::response(['app' => 'Koma', 'api' => 'v1', 'version' => '0.1.0', 'laravel_rust' => '0.1.4']),
            'api.koma.example/api/v1/me' => Http::response(['me' => $this->apiMe(), 'profile' => $this->apiProfile()]),
            'api.koma.example/api/v1/discover' => Http::response([
                'featured' => null,
                'continuing' => [['series' => ['id' => 1, 'slug' => 'starlight-relay', 'title' => 'Starlight Relay'], 'progress' => 2]],
                'popular' => [['id' => 2, 'slug' => 'paper-lantern-club', 'title' => 'Paper Lantern Club']],
                'airing' => [],
                'top_rated' => [],
                'oshi' => null,
                'born_today' => [],
            ]),
        ]);

        $this->signIn()
            ->get('/')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('Home')
                ->where('api.online', true)
                ->where('me.name', 'Mika Hoshino')
                ->where('discover.continuing.0.progress', 2)
                ->where('discover.popular.0.slug', 'paper-lantern-club')
            );
    }

    public function test_home_still_draws_when_the_shelves_fail(): void
    {
        Http::fake([
            'api.koma.example/api/v1/meta' => Http::response(['app' => 'Koma', 'api' => 'v1', 'version' => '0.1.0', 'laravel_rust' => '0.1.4']),
            'api.koma.example/api/v1/me' => Http::response(['me' => $this->apiMe(), 'profile' => $this->apiProfile()]),
            'api.koma.example/api/v1/discover' => Http::response(['message' => 'Busy'], 500),
        ]);

        $this->signIn()
            ->get('/')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->where('me.name', 'Mika Hoshino')
                ->where('discover', null)
            );
    }

    public function test_home_for_guests_has_no_greeting_and_does_not_ask_who_they_are(): void
    {
        Http::fake([
            'api.koma.example/api/v1/meta' => Http::response(['app' => 'Koma', 'api' => 'v1', 'version' => '0.1.0', 'laravel_rust' => '0.1.4']),
        ]);

        $this->get('/')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page->component('Home')->where('me', null));

        Http::assertSentCount(1);
    }

    public function test_home_sends_a_fan_with_a_revoked_token_to_sign_in(): void
    {
        Http::fake([
            'api.koma.example/api/v1/meta' => Http::response(['app' => 'Koma', 'api' => 'v1', 'version' => '0.1.0', 'laravel_rust' => '0.1.4']),
            'api.koma.example/api/v1/me' => Http::response(['message' => 'Unauthenticated.'], 401),
        ]);

        $this->signIn()->get('/')->assertRedirect('/login');

        $this->assertNull($this->tokens->get());
    }
}
