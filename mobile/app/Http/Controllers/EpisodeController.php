<?php

namespace App\Http\Controllers;

use App\Exceptions\Api\NotFound;
use App\Services\KomaApi;
use Illuminate\Http\Request;
use Illuminate\Support\Arr;
use Inertia\Inertia;
use Inertia\Response;

/**
 * One episode and what fans have posted about it. The API has no endpoint for a single episode,
 * so this reads the series and picks it out.
 */
class EpisodeController extends Controller
{
    public function show(Request $request, string $slug, int $number, KomaApi $api): Response
    {
        $detail = $api->series($slug);
        $episode = Arr::first($detail['episodes'], fn (array $episode) => ($episode['number'] ?? null) === $number);

        if ($episode === null) {
            throw new NotFound;
        }

        $numbers = array_column($detail['episodes'], 'number');
        $progress = (int) ($detail['entry']['progress'] ?? 0);
        $feed = $api->episodePosts($slug, $number, $request->integer('before') ?: null);

        return Inertia::render('series/Episode', [
            'series' => $detail['series'],
            'episode' => $episode,
            'watched' => $number <= $progress,
            'covered' => in_array($number, $detail['covered'], true),
            'previous' => in_array($number - 1, $numbers, true) ? $number - 1 : null,
            'next' => in_array($number + 1, $numbers, true) ? $number + 1 : null,
            'posts' => Inertia::merge($feed['posts']),
            'older' => $feed['next'],
        ]);
    }
}
