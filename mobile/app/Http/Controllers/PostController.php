<?php

namespace App\Http\Controllers;

use App\Services\KomaApi;
use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use Inertia\Inertia;
use Inertia\Response;

/** Writing, reading and deleting posts. The API decides what is valid; this checks the obvious first. */
class PostController extends Controller
{
    /** The composer, already about an episode when it was opened from one. */
    public function create(Request $request, KomaApi $api): Response
    {
        $about = $request->validate([
            'series' => ['nullable', 'string', 'max:120', 'regex:/^[A-Za-z0-9-]+$/'],
            'ep' => ['nullable', 'integer', 'min:1', 'max:10000'],
        ]);
        $series = isset($about['series']) ? $api->series($about['series'])['series'] : null;

        return Inertia::render('posts/Create', [
            'series' => $series,
            'episode' => $series !== null && isset($about['ep']) ? (int) $about['ep'] : null,
        ]);
    }

    public function store(Request $request, KomaApi $api): RedirectResponse
    {
        $post = $request->validate([
            'body' => ['nullable', 'string', 'max:2000'],
            'photos' => ['array', 'max:4'],
            'photos.*' => ['image', 'max:10240'],
            'alts' => ['array', 'max:4'],
            'alts.*' => ['nullable', 'string', 'max:300'],
            'series' => ['nullable', 'string', 'max:120'],
            'episode' => ['nullable', 'integer', 'min:1', 'max:10000'],
            'spoiler' => ['boolean'],
        ]);

        $created = $api->publish(
            (string) ($post['body'] ?? ''),
            array_values($request->file('photos', [])),
            array_map(fn ($alt) => (string) $alt, array_values($post['alts'] ?? [])),
            $post['series'] ?? null,
            isset($post['episode']) ? (int) $post['episode'] : null,
            (bool) ($post['spoiler'] ?? false),
        );

        return redirect()->route('posts.show', ['post' => $created['id']]);
    }

    public function show(Request $request, int $post, KomaApi $api): Response
    {
        return Inertia::render('posts/Show', [
            'post' => $api->post($post, $request->boolean('show')),
        ]);
    }

    public function destroy(Request $request, int $post, KomaApi $api): RedirectResponse
    {
        $api->deletePost($post);

        return redirect()->route('me');
    }
}
