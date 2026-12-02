<?php

namespace Tests\Feature;

use Illuminate\Http\Client\Request;
use Illuminate\Support\Facades\Http;
use Inertia\Testing\AssertableInertia as Assert;
use Tests\TestCase;

class SignInTest extends TestCase
{
    public function test_guests_see_the_sign_in_screen(): void
    {
        $this->get('/login')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('Login')
                ->where('server', 'https://api.koma.example')
            );
    }

    public function test_signed_in_fans_who_open_sign_in_go_to_their_profile(): void
    {
        $this->signIn()->get('/login')->assertRedirect('/me');
    }

    public function test_a_successful_sign_in_stores_the_token(): void
    {
        Http::fake([
            'api.koma.example/api/v1/tokens' => Http::response(['token' => 'koma_fresh', 'user' => $this->apiMe()]),
        ]);

        $this->post('/login', ['email' => 'mika@koma.example', 'password' => 'secret-password'])
            ->assertRedirect('/me')
            ->assertSessionHasNoErrors();

        $this->assertSame('koma_fresh', $this->tokens->get());
        Http::assertSent(fn (Request $request) => $request->method() === 'POST'
            && $request->url() === 'https://api.koma.example/api/v1/tokens'
            && $request->data() === [
                'email' => 'mika@koma.example',
                'password' => 'secret-password',
                'device_name' => 'Koma mobile (browser)',
            ]);
    }

    public function test_after_signing_in_a_guest_lands_where_they_were_going(): void
    {
        Http::fake([
            'api.koma.example/api/v1/tokens' => Http::response(['token' => 'koma_fresh', 'user' => $this->apiMe()]),
        ]);

        $this->get('/@hikari')->assertRedirect('/login');

        $this->post('/login', ['email' => 'mika@koma.example', 'password' => 'secret-password'])
            ->assertRedirect('/@hikari');
    }

    public function test_a_422_shows_the_api_field_errors(): void
    {
        Http::fake([
            'api.koma.example/api/v1/tokens' => Http::response([
                'message' => 'These credentials do not match our records.',
                'errors' => ['email' => ['These credentials do not match our records.']],
            ], 422),
        ]);

        $this->from('/login')
            ->post('/login', ['email' => 'mika@koma.example', 'password' => 'wrong'])
            ->assertRedirect('/login')
            ->assertSessionHasErrors(['email' => 'These credentials do not match our records.']);

        $this->assertNull($this->tokens->get());
    }

    public function test_api_errors_for_fields_the_form_does_not_have_are_shown_under_email(): void
    {
        Http::fake([
            'api.koma.example/api/v1/tokens' => Http::response([
                'message' => 'The given data was invalid.',
                'errors' => ['device_name' => ['The device name is too long.']],
            ], 422),
        ]);

        $this->from('/login')
            ->post('/login', ['email' => 'mika@koma.example', 'password' => 'secret-password'])
            ->assertSessionHasErrors(['email' => 'The device name is too long.']);
    }

    public function test_two_step_sign_in_asks_for_the_code_then_signs_in_with_it(): void
    {
        Http::fake(fn (Request $request) => ($request['code'] ?? null) === '123456'
            ? Http::response(['token' => 'koma_two_step', 'user' => $this->apiMe(['two_factor' => true])])
            : Http::response([
                'message' => 'Enter the code from your authenticator app.',
                'errors' => ['code' => ['Enter the code from your authenticator app.']],
            ], 422));

        $credentials = ['email' => 'mika@koma.example', 'password' => 'secret-password'];

        $this->from('/login')
            ->post('/login', $credentials)
            ->assertRedirect('/login')
            ->assertSessionHasErrors(['code' => 'Enter the code from your authenticator app.'])
            ->assertSessionDoesntHaveErrors(['email', 'password']);
        $this->assertNull($this->tokens->get());

        $this->from('/login')
            ->post('/login', [...$credentials, 'code' => '000000'])
            ->assertSessionHasErrors('code');
        $this->assertNull($this->tokens->get());

        $this->from('/login')
            ->post('/login', [...$credentials, 'code' => '123456'])
            ->assertRedirect('/me')
            ->assertSessionHasNoErrors();
        $this->assertSame('koma_two_step', $this->tokens->get());

        Http::assertSentCount(3);
        Http::assertSent(fn (Request $request) => ! array_key_exists('code', $request->data()));
    }

    public function test_too_many_attempts_says_how_long_to_wait(): void
    {
        Http::fake([
            'api.koma.example/api/v1/tokens' => Http::response(['message' => 'Too Many Attempts.'], 429, ['Retry-After' => '42']),
        ]);

        $this->from('/login')
            ->post('/login', ['email' => 'mika@koma.example', 'password' => 'secret-password'])
            ->assertSessionHasErrors(['email' => 'Too many tries. Wait 42 seconds and try again.']);
    }

    public function test_an_unreachable_server_is_reported_on_the_form(): void
    {
        Http::fake(['api.koma.example/*' => Http::failedConnection()]);

        $this->from('/login')
            ->post('/login', ['email' => 'mika@koma.example', 'password' => 'secret-password'])
            ->assertSessionHasErrors(['email' => "Can't reach Koma's server. Check your connection and try again."]);

        $this->assertNull($this->tokens->get());
    }

    public function test_the_form_is_checked_before_calling_the_api(): void
    {
        Http::fake();

        $this->from('/login')
            ->post('/login', ['email' => 'not-an-email', 'password' => ''])
            ->assertSessionHasErrors(['email', 'password']);

        Http::assertNothingSent();
    }
}
