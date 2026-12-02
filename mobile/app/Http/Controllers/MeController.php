<?php

namespace App\Http\Controllers;

use App\Services\AppLock;
use App\Services\KomaApi;
use Illuminate\Http\Request;
use Inertia\Inertia;
use Inertia\Response;

class MeController extends Controller
{
    public function show(Request $request, KomaApi $api, AppLock $lock): Response
    {
        ['me' => $me, 'profile' => $profile] = $api->me();

        // Lets a profile link that leads back to this fan open this screen instead.
        $request->session()->put('koma.handle', $me['handle'] ?? null);

        $feed = $api->userPosts((string) ($me['handle'] ?? ''), $request->integer('before') ?: null);

        return Inertia::render('Me', [
            'me' => $me,
            'profile' => $profile,
            'locked' => $lock->enabled(),
            'posts' => Inertia::merge($feed['posts']),
            'older' => $feed['next'],
        ]);
    }
}
