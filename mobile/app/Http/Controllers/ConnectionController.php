<?php

namespace App\Http\Controllers;

use App\Services\KomaApi;
use Illuminate\Http\Request;
use Inertia\Inertia;
use Inertia\Response;

/** A fan's followers, or the people they follow, 30 at a time. "Older" appends the next page. */
class ConnectionController extends Controller
{
    /**
     * @param  'followers'|'following'  $direction
     */
    public function index(Request $request, string $handle, string $direction, KomaApi $api): Response
    {
        $before = $request->query('before');
        $before = is_string($before) && $before !== '' ? $before : null;

        $page = $direction === 'followers'
            ? $api->followers($handle, $before)
            : $api->following($handle, $before);

        return Inertia::render('Connections', [
            'handle' => $handle,
            'direction' => $direction,
            'people' => Inertia::merge($page['data']),
            'next' => $page['next'],
        ]);
    }
}
