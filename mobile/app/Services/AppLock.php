<?php

namespace App\Services;

use Illuminate\Support\Facades\Date;
use Native\Mobile\SecureStorage;

/**
 * Locks Koma behind Face ID or a fingerprint (the phone's passcode as the fallback), for fans who
 * share a phone or hand it round at a screening. The switch lives in the Keychain / Keystore next
 * to the sign-in token; whether this visit is unlocked lives in the session.
 *
 * It keeps a curious friend out, not a determined attacker: the sign-in token is what protects
 * the account, and it never leaves secure storage.
 */
class AppLock
{
    public const KEY = 'koma.app_lock';

    /** Seconds without a screen change before Koma locks again. */
    public const IDLE = 10 * 60;

    public function __construct(private readonly TokenStore $tokens) {}

    public function enabled(): bool
    {
        return $this->tokens->onDevice()
            ? app(SecureStorage::class)->get(self::KEY) === 'on'
            : session()->get(self::KEY) === 'on';
    }

    public function enable(): void
    {
        $this->tokens->onDevice()
            ? app(SecureStorage::class)->set(self::KEY, 'on')
            : session()->put(self::KEY, 'on');

        $this->unlock();
    }

    public function disable(): void
    {
        $this->tokens->onDevice()
            ? app(SecureStorage::class)->delete(self::KEY)
            : session()->forget(self::KEY);
    }

    /** Whether the fan must unlock before seeing the next screen. */
    public function locked(): bool
    {
        if (! $this->enabled()) {
            return false;
        }

        $seen = session()->get('koma.seen_at');

        return ! is_int($seen) || Date::now()->getTimestamp() - $seen > self::IDLE;
    }

    public function unlock(): void
    {
        $this->touch();
    }

    /** Asks again on the next screen, as when the app has just been opened. */
    public function relock(): void
    {
        session()->forget('koma.seen_at');
    }

    /** Keeps the visit unlocked while the fan is using the app. */
    public function touch(): void
    {
        session()->put('koma.seen_at', Date::now()->getTimestamp());
    }

    public function forget(): void
    {
        $this->disable();
        session()->forget('koma.seen_at');
    }
}
