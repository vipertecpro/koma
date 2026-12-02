<?php

namespace Tests;

use App\Services\Reminders;
use App\Services\TokenStore;
use Illuminate\Foundation\Testing\TestCase as BaseTestCase;
use Illuminate\Support\Facades\Http;
use Tests\Fakes\FakeReminders;
use Tests\Fakes\FakeTokenStore;

abstract class TestCase extends BaseTestCase
{
    protected FakeTokenStore $tokens;

    protected FakeReminders $reminders;

    protected function setUp(): void
    {
        parent::setUp();

        // A test that forgets Http::fake() fails instead of calling the real API.
        Http::preventStrayRequests();

        // The same values on every machine, whatever .env says.
        config([
            'koma.api.url' => 'https://api.koma.example',
            'koma.api.ca' => true,
        ]);

        // Signed out, with the token kept in memory. signIn() hands one over.
        $this->app->instance(TokenStore::class, $this->tokens = new FakeTokenStore);
        $this->app->instance(Reminders::class, $this->reminders = new FakeReminders);
    }

    /** Acts as a fan whose device holds this API token. */
    protected function signIn(string $token = 'koma_test-token'): static
    {
        $this->tokens->put($token);

        return $this;
    }

    /**
     * The signed-in fan, as POST /api/v1/tokens and GET /api/v1/me send them.
     *
     * @return array<string, mixed>
     */
    protected function apiMe(array $overrides = []): array
    {
        return [
            'id' => 7,
            'name' => 'Mika Hoshino',
            'handle' => 'mika',
            'email' => 'mika@koma.example',
            'avatar_url' => '/storage/avatars/7-mika.jpg',
            'verified_email' => true,
            'two_factor' => false,
            'is_staff' => false,
            'standing' => 'active',
            ...$overrides,
        ];
    }

    /**
     * A Profile as the API sends it.
     *
     * @return array<string, mixed>
     */
    protected function apiProfile(array $overrides = []): array
    {
        return [
            'id' => 12,
            'name' => 'Hikari Sato',
            'handle' => 'hikari',
            'bio' => 'Rewatching Starlight Relay for the fourth time.',
            'pronouns' => 'she/her',
            'links' => [['label' => 'Blog', 'url' => 'https://hikari.example']],
            'favourite_genres' => ['Mecha', 'Slice of life'],
            'avatar_url' => '/storage/avatars/12-hikari.jpg',
            'cover_url' => '/storage/covers/12-hikari.jpg',
            'followers_count' => 1520,
            'following_count' => 48,
            'verified' => true,
            'joined' => 'March 2025',
            ...$overrides,
        ];
    }

    /**
     * A PersonSummary as the API sends it.
     *
     * @return array<string, mixed>
     */
    protected function apiPerson(int $id, string $handle): array
    {
        return [
            'id' => $id,
            'name' => ucfirst($handle),
            'handle' => $handle,
            'avatar_url' => null,
            'verified' => false,
            'bio' => null,
        ];
    }

    /**
     * Empty post feeds, for screens that list posts beside what a test is about.
     *
     * @return array<string, mixed>
     */
    protected function noPosts(): array
    {
        return [
            'api.koma.example/api/v1/users/*/posts*' => Http::response(['posts' => [], 'next' => null]),
            'api.koma.example/api/v1/series/*/episodes/*/posts*' => Http::response(['posts' => [], 'next' => null]),
        ];
    }
}
