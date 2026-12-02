<?php

namespace App\Http\Controllers;

use App\Services\KomaApi;
use Illuminate\Http\RedirectResponse;

/**
 * 聖地巡礼: stamps a real place from a story in the fan's book. The phone decided the fan is
 * there; only the place goes to the server, never where the fan is.
 */
class PlaceStampController extends Controller
{
    public function store(int $place, KomaApi $api): RedirectResponse
    {
        $api->stamp($place);

        return back()->with('status', 'Stamped. 巡礼, おつかれさまでした.');
    }

    public function destroy(int $place, KomaApi $api): RedirectResponse
    {
        $api->unstamp($place);

        return back()->with('status', 'The stamp is out of your book.');
    }
}
