<?php

namespace App\Http\Controllers;

use App\Services\KomaApi;
use Illuminate\Http\RedirectResponse;

/** お誕生日おめでとう: a fan's birthday wish to a character, once a year, on the day in Japan. */
class BirthdayWishController extends Controller
{
    public function store(string $slug, KomaApi $api): RedirectResponse
    {
        $api->wish($slug);

        return back();
    }
}
