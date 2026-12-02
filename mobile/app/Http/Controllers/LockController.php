<?php

namespace App\Http\Controllers;

use App\Services\AppLock;
use Illuminate\Http\RedirectResponse;
use Inertia\Inertia;
use Inertia\Response;

/**
 * The lock screen. The phone checks the face or fingerprint (Face ID, Touch ID, Android
 * biometrics, with the passcode as the fallback) and the screen then posts here to carry on.
 */
class LockController extends Controller
{
    private const CHALLENGE = 'koma.unlock_challenge';

    public function show(AppLock $lock): Response|RedirectResponse
    {
        if (! $lock->locked()) {
            return redirect()->intended(route('home'));
        }

        session()->put(self::CHALLENGE, true);

        return Inertia::render('Locked');
    }

    /** Only after the lock screen asked: a stray POST can't unlock the app. */
    public function store(AppLock $lock): RedirectResponse
    {
        if (! session()->pull(self::CHALLENGE)) {
            return redirect()->route('locked');
        }

        $lock->unlock();

        return redirect()->intended(route('home'));
    }
}
