<?php

namespace App\Http\Controllers;

use App\Services\KomaApi;
use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;

/** A fan's watchlist entry for one series: its status, how far they are, and their score. */
class WatchlistEntryController extends Controller
{
    public function update(Request $request, string $slug, KomaApi $api): RedirectResponse
    {
        // The API owns the list of statuses and answers an unknown one with a 422.
        $entry = $request->validate([
            'status' => ['required', 'string', 'max:20'],
            'progress' => ['required', 'integer', 'min:0'],
            'score' => ['nullable', 'integer', 'between:1,10'],
        ]);

        $api->saveWatchlistEntry($slug, $entry['status'], (int) $entry['progress'], isset($entry['score']) ? (int) $entry['score'] : null);

        return back();
    }
}
