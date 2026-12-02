<?php

namespace App\Http\Controllers;

use App\Services\AppLock;
use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;

/** Turns the Face ID / fingerprint lock on or off. The screen asks for the face or finger first. */
class AppLockController extends Controller
{
    public function update(Request $request, AppLock $lock): RedirectResponse
    {
        $request->validate(['enabled' => ['required', 'boolean']]);

        if ($request->boolean('enabled')) {
            $lock->enable();

            return back()->with('status', 'Koma is locked when you step away for 10 minutes.');
        }

        $lock->disable();

        return back()->with('status', 'The app lock is off.');
    }
}
