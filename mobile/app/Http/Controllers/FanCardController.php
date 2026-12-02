<?php

namespace App\Http\Controllers;

use App\Services\KomaApi;
use Inertia\Inertia;
use Inertia\Response;

/** The fan's own card, to show at a convention: friends scan it to open their profile. */
class FanCardController extends Controller
{
    public function show(KomaApi $api): Response
    {
        return Inertia::render('FanCard', ['card' => $api->card()]);
    }
}
