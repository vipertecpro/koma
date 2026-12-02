<?php

namespace App\Services;

use Illuminate\Contracts\Encryption\DecryptException;
use Illuminate\Support\Facades\Crypt;
use Native\Mobile\SecureStorage;
use Native\Mobile\System;
use RuntimeException;

/**
 * Where the app keeps the API token it signed in with.
 *
 * On a phone that's NativePHP's SecureStorage: the iOS Keychain or the Android Keystore, so the
 * token survives restarts and never sits in a file or the database. A desktop browser has no
 * SecureStorage, so there the token goes into the Laravel session, encrypted with APP_KEY, and
 * local development works the same way. Tests swap this class for Tests\Fakes\FakeTokenStore.
 */
class TokenStore
{
    public const KEY = 'koma.api_token';

    public function get(): ?string
    {
        $token = $this->onDevice()
            ? app(SecureStorage::class)->get(self::KEY)
            : $this->fromSession();

        return is_string($token) && $token !== '' ? $token : null;
    }

    /**
     * @throws RuntimeException when the device refused to save it.
     */
    public function put(string $token): void
    {
        if (! $this->onDevice()) {
            session()->put(self::KEY, Crypt::encryptString($token));

            return;
        }

        if (! app(SecureStorage::class)->set(self::KEY, $token)) {
            throw new RuntimeException('Secure storage did not save the sign-in token.');
        }
    }

    public function forget(): void
    {
        if ($this->onDevice()) {
            app(SecureStorage::class)->delete(self::KEY);
        }

        // Also on a device: a session copy can't exist there, but clearing it costs nothing.
        session()->forget(self::KEY);
    }

    /**
     * Inside the native app, or in a `native:jump` session, where the phone answers bridge
     * calls for PHP running on the Mac. Anywhere else (Herd, tests) there's no SecureStorage.
     */
    public function onDevice(): bool
    {
        return (bool) config('nativephp-internal.running') || System::runningInJump();
    }

    private function fromSession(): ?string
    {
        $sealed = session()->get(self::KEY);

        if (! is_string($sealed)) {
            return null;
        }

        try {
            return Crypt::decryptString($sealed);
        } catch (DecryptException) {
            // Sealed with an older APP_KEY: as good as signed out.
            return null;
        }
    }
}
