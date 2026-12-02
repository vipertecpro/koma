<?php

namespace App\Http\Controllers;

use App\Services\KomaApi;
use App\Services\Reminders;
use Illuminate\Http\RedirectResponse;

/**
 * 推し: the one character a fan holds dearest. Choosing one also sets a reminder on the phone for
 * their birthday every year; letting go clears it.
 */
class OshiController extends Controller
{
    public function update(string $slug, KomaApi $api, Reminders $reminders): RedirectResponse
    {
        ['character' => $character, 'bonds' => $bonds] = $api->chooseOshi($slug);

        $reminders->oshi($character, is_array($bonds['birthday'] ?? null) ? $bonds['birthday'] : null);

        return back()->with('status', "{$character['name']} is your 推し now.");
    }

    public function destroy(string $slug, KomaApi $api, Reminders $reminders): RedirectResponse
    {
        $api->releaseOshi($slug);
        $reminders->oshi(null, null);

        return back();
    }
}
