<?php

namespace App\Http\Controllers;

use App\Exceptions\Api\ApiFailed;
use App\Exceptions\Api\InvalidInput;
use App\Services\AppLock;
use App\Services\KomaApi;
use App\Services\Reminders;
use App\Services\TokenStore;
use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use Illuminate\Support\Arr;
use Illuminate\Validation\ValidationException;
use Inertia\Inertia;
use Inertia\Response;
use Native\Mobile\Facades\System;
use RuntimeException;

/** Signing in and out. The API issues one token per device; this app keeps it in TokenStore. */
class SessionController extends Controller
{
    public function create(): Response
    {
        return Inertia::render('Login', [
            'server' => rtrim((string) config('koma.api.url'), '/'),
        ]);
    }

    public function store(Request $request, KomaApi $api, TokenStore $tokens): RedirectResponse
    {
        $credentials = $request->validate([
            'email' => ['required', 'string', 'email', 'max:255'],
            'password' => ['required', 'string'],
            'code' => ['nullable', 'string', 'max:16'],
        ]);

        try {
            $signedIn = $api->signIn(
                $credentials['email'],
                $credentials['password'],
                $this->deviceName($tokens),
                filled($credentials['code'] ?? null) ? $credentials['code'] : null,
            );
        } catch (InvalidInput $e) {
            throw ValidationException::withMessages($this->formErrors($e));
        } catch (ApiFailed $e) {
            throw ValidationException::withMessages(['email' => $e->getMessage()]);
        }

        try {
            $tokens->put($signedIn['token']);
        } catch (RuntimeException) {
            // Don't leave a working token on the server that no device holds.
            rescue(fn () => $api->signOut($signedIn['token']), report: false);

            throw ValidationException::withMessages(['email' => "This device couldn't save your sign-in. Try again."]);
        }

        $request->session()->regenerate();
        $request->session()->put('koma.handle', $signedIn['user']['handle'] ?? null);

        return redirect()->intended(route('me'));
    }

    public function destroy(Request $request, KomaApi $api, TokenStore $tokens, AppLock $lock, Reminders $reminders): RedirectResponse
    {
        try {
            $api->signOut();
        } catch (ApiFailed) {
            // Offline: forget the token here anyway. It stays valid on the server until the
            // fan signs out of this device from the web app.
        }

        $tokens->forget();
        // The next fan to sign in on this phone starts without this one's lock or reminders.
        $lock->forget();
        $reminders->oshi(null, null);
        $request->session()->invalidate();
        $request->session()->regenerateToken();

        return redirect()->route('login')->with('status', 'Signed out. See you soon!');
    }

    /** The name the token gets on the server, so a list of signed-in devices can tell them apart. */
    private function deviceName(TokenStore $tokens): string
    {
        if (! $tokens->onDevice()) {
            return 'Koma mobile (browser)';
        }

        return match (System::platform()) {
            'ios' => 'Koma for iOS',
            'android' => 'Koma for Android',
            default => 'Koma mobile',
        };
    }

    /**
     * The form has email, password and code fields. Anything else the API rejects (such as the
     * device name) is shown under email.
     *
     * @return array<string, list<string>>
     */
    private function formErrors(InvalidInput $e): array
    {
        $errors = Arr::only($e->errors, ['email', 'password', 'code']);
        $others = Arr::flatten(Arr::except($e->errors, ['email', 'password', 'code']));

        if ($others !== [] || $errors === []) {
            $errors['email'] = [...($errors['email'] ?? []), ...($others ?: [$e->getMessage()])];
        }

        return $errors;
    }
}
