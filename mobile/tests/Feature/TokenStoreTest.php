<?php

namespace Tests\Feature;

use App\Services\TokenStore;
use Illuminate\Support\Facades\Http;
use Native\Mobile\System;
use Native\Mobile\Testing\FakeBridge;
use Native\Mobile\Testing\Native;
use RuntimeException;
use Tests\TestCase;

class TokenStoreTest extends TestCase
{
    protected function tearDown(): void
    {
        System::rememberPlatform(null);

        parent::tearDown();
    }

    public function test_in_a_browser_the_token_is_kept_encrypted_in_the_session(): void
    {
        $store = new TokenStore;

        $store->put('koma_secret');

        $this->assertFalse($store->onDevice());
        $this->assertSame('koma_secret', $store->get());
        $this->assertIsString(session(TokenStore::KEY));
        $this->assertStringNotContainsString('koma_secret', session(TokenStore::KEY));

        $store->forget();

        $this->assertNull($store->get());
        $this->assertNull(session(TokenStore::KEY));
    }

    public function test_on_a_device_the_token_is_kept_in_secure_storage(): void
    {
        config(['nativephp-internal.running' => true]);
        $bridge = $this->fakeSecureStorage();
        $store = new TokenStore;

        $store->put('koma_secret');

        $this->assertTrue($store->onDevice());
        $this->assertSame('koma_secret', $store->get());
        $this->assertNull(session(TokenStore::KEY));
        $bridge->assertCalled('SecureStorage.Set', fn (array $params) => $params === ['key' => TokenStore::KEY, 'value' => 'koma_secret']);

        $store->forget();

        $this->assertNull($store->get());
        $bridge->assertCalled('SecureStorage.Delete', fn (array $params) => $params['key'] === TokenStore::KEY);
    }

    public function test_on_a_device_a_token_the_keychain_refused_is_an_error(): void
    {
        config(['nativephp-internal.running' => true]);
        Native::fakeBridge()->respondTo('SecureStorage.Set', ['success' => false]);

        $this->expectException(RuntimeException::class);

        (new TokenStore)->put('koma_secret');
    }

    public function test_signing_in_on_a_phone_names_the_device_and_keeps_the_token_in_secure_storage(): void
    {
        config(['nativephp-internal.running' => true]);
        $this->app->instance(TokenStore::class, new TokenStore);
        $bridge = $this->fakeSecureStorage()
            ->respondTo('Device.GetInfo', ['info' => json_encode(['platform' => 'ios'])]);
        Http::fake([
            'api.koma.example/api/v1/tokens' => Http::response(['token' => 'koma_phone', 'user' => $this->apiMe()]),
        ]);

        $this->post('/login', ['email' => 'mika@koma.example', 'password' => 'secret-password'])
            ->assertRedirect('/me');

        $bridge->assertCalled('SecureStorage.Set', fn (array $params) => $params['value'] === 'koma_phone');
        Http::assertSent(fn ($request) => $request['device_name'] === 'Koma for iOS');
    }

    public function test_a_sign_in_the_phone_could_not_save_is_revoked_again(): void
    {
        config(['nativephp-internal.running' => true]);
        $this->app->instance(TokenStore::class, new TokenStore);
        Native::fakeBridge()->respondTo('SecureStorage.Set', ['success' => false]);
        Http::fake([
            'api.koma.example/api/v1/tokens' => Http::response(['token' => 'koma_phone', 'user' => $this->apiMe()]),
            'api.koma.example/api/v1/tokens/current' => Http::response(null, 204),
        ]);

        $this->from('/login')
            ->post('/login', ['email' => 'mika@koma.example', 'password' => 'secret-password'])
            ->assertRedirect('/login')
            ->assertSessionHasErrors(['email' => "This device couldn't save your sign-in. Try again."]);

        Http::assertSent(fn ($request) => $request->method() === 'DELETE'
            && $request->hasHeader('Authorization', 'Bearer koma_phone'));
    }

    /** A keychain that behaves like the real one, through NativePHP's fake bridge. */
    private function fakeSecureStorage(): FakeBridge
    {
        $items = [];

        return Native::fakeBridge()
            ->respondTo('SecureStorage.Set', function (array $params) use (&$items) {
                $items[$params['key']] = $params['value'];

                return ['success' => true];
            })
            ->respondTo('SecureStorage.Get', function (array $params) use (&$items) {
                return ['value' => $items[$params['key']] ?? null];
            })
            ->respondTo('SecureStorage.Delete', function (array $params) use (&$items) {
                unset($items[$params['key']]);

                return ['success' => true];
            });
    }
}
