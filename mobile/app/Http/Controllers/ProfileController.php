<?php

namespace App\Http\Controllers;

use App\Services\KomaApi;
use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use Inertia\Inertia;
use Inertia\Response;

class ProfileController extends Controller
{
    public function show(Request $request, string $handle, KomaApi $api): Response|RedirectResponse
    {
        if ($handle === $request->session()->get('koma.handle')) {
            return redirect()->route('me');
        }

        $profile = $api->profile($handle);
        $feed = $api->userPosts($handle, $request->integer('before') ?: null);

        return Inertia::render('Profile', [
            ...$profile,
            'posts' => Inertia::merge($feed['posts']),
            'older' => $feed['next'],
        ]);
    }
}
