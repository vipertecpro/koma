<?php

namespace Tests\Feature;

use Illuminate\Http\Client\Request;
use Illuminate\Support\Facades\Http;
use Inertia\Testing\AssertableInertia as Assert;
use PHPUnit\Framework\Attributes\DataProvider;
use Tests\TestCase;

class HomeTest extends TestCase
{
    protected function setUp(): void
    {
        parent::setUp();

        // The same values on every machine, whatever .env says.
        config([
            'koma.api.url' => 'https://api.koma.example',
            'koma.api.ca' => true,
        ]);
    }

    public function test_home_shows_the_api_versions_when_the_api_answers(): void
    {
        Http::fake([
            'api.koma.example/api/v1/meta' => Http::response([
                'app' => 'Koma',
                'api' => 'v1',
                'version' => '0.1.0',
                'laravel_rust' => '0.1.4',
            ]),
        ]);

        $this->get('/')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('Home')
                ->has('api', fn (Assert $api) => $api
                    ->where('online', true)
                    ->where('url', 'https://api.koma.example')
                    ->where('app', 'Koma')
                    ->where('api', 'v1')
                    ->where('version', '0.1.0')
                    ->where('laravelRust', '0.1.4')
                )
            );

        Http::assertSent(fn (Request $request) => $request->method() === 'GET'
            && $request->url() === 'https://api.koma.example/api/v1/meta'
            && $request->hasHeader('Accept', 'application/json'));
    }

    /**
     * @param  callable(): mixed  $response
     */
    #[DataProvider('failedCalls')]
    public function test_home_shows_the_offline_state_when_the_call_fails(callable $response, string $reason, ?int $status): void
    {
        Http::fake(['api.koma.example/*' => $response()]);

        $this->get('/')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('Home')
                ->has('api', fn (Assert $api) => $api
                    ->where('online', false)
                    ->where('url', 'https://api.koma.example')
                    ->where('reason', $reason)
                    ->where('status', $status)
                )
            );
    }

    /**
     * @return array<string, array{callable(): mixed, string, int|null}>
     */
    public static function failedCalls(): array
    {
        return [
            'server unreachable' => [fn () => Http::failedConnection(), 'unreachable', null],
            'server error' => [fn () => Http::response('Server Error', 500), 'http_error', 500],
            'not the meta JSON' => [fn () => Http::response(['hello' => 'world']), 'bad_payload', 200],
        ];
    }

    public function test_a_missing_ca_bundle_shows_the_offline_state_without_calling_the_api(): void
    {
        config(['koma.api.ca' => '/nowhere/ca.pem']);
        Http::fake();

        $this->get('/')
            ->assertOk()
            ->assertInertia(fn (Assert $page) => $page
                ->component('Home')
                ->where('api.online', false)
                ->where('api.reason', 'ca_missing')
            );

        Http::assertNothingSent();
    }
}
