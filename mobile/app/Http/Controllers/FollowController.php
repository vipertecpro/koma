<?php

namespace App\Http\Controllers;

use App\Services\KomaApi;
use Illuminate\Http\RedirectResponse;

class FollowController extends Controller
{
    public function store(string $handle, KomaApi $api): RedirectResponse
    {
        $api->follow($handle);

        return back();
    }

    public function destroy(string $handle, KomaApi $api): RedirectResponse
    {
        $api->unfollow($handle);

        return back();
    }
}
