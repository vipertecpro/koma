<?php

namespace App\Exceptions\Api;

use Illuminate\Http\Request;
use Inertia\Inertia;
use Symfony\Component\HttpFoundation\Response;

/** A 404: no such fan, or one who has been banned. */
class NotFound extends ApiFailed
{
    public function __construct()
    {
        parent::__construct('http_error', 404, 'Nobody here by that name.');
    }

    public function render(Request $request): Response
    {
        return Inertia::render('NotFound', [
            'handle' => $request->route('handle'),
        ])->toResponse($request)->setStatusCode(404);
    }
}
