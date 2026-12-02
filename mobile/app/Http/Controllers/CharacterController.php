<?php

namespace App\Http\Controllers;

use App\Services\KomaApi;
use Inertia\Inertia;
use Inertia\Response;

class CharacterController extends Controller
{
    /** A character, the series they appear in, and the rest of the cast of the one they're best known from. */
    public function show(string $slug, KomaApi $api): Response
    {
        return Inertia::render('characters/Show', $api->character($slug));
    }
}
