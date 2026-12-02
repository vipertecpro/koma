<?php

namespace App\Http\Controllers;

use App\Services\KomaApi;
use Illuminate\Http\RedirectResponse;

/** "I've watched it": moves the fan's progress up to this episode, never back. */
class WatchedEpisodeController extends Controller
{
    public function store(string $slug, int $number, KomaApi $api): RedirectResponse
    {
        $api->markWatched($slug, $number);

        return back();
    }
}
