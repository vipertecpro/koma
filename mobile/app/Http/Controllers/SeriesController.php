<?php

namespace App\Http\Controllers;

use App\Services\KomaApi;
use Illuminate\Http\Request;
use Inertia\Inertia;
use Inertia\Response;

class SeriesController extends Controller
{
    /** The catalogue, most watched first, 24 at a time. "More" appends the next page. */
    public function index(Request $request, KomaApi $api): Response
    {
        $q = $request->query('q');
        $q = is_string($q) ? mb_substr(trim($q), 0, 100) : '';
        $page = max(1, (int) $request->query('page', '1'));

        $result = $api->browseSeries($q, $page);

        return Inertia::render('series/Index', [
            'q' => $q,
            'series' => Inertia::merge($result['data']),
            'page' => $result['page'],
            'hasMore' => $result['has_more'],
        ]);
    }

    public function show(string $slug, KomaApi $api): Response
    {
        return Inertia::render('series/Show', $api->series($slug));
    }
}
