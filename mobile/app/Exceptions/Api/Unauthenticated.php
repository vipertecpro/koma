<?php

namespace App\Exceptions\Api;

use App\Services\TokenStore;
use Illuminate\Http\Request;
use Symfony\Component\HttpFoundation\Response;

/**
 * A 401: the token was revoked (signed out elsewhere, or by staff), or there isn't one.
 * Forget it and send the fan back to the sign-in screen.
 */
class Unauthenticated extends ApiFailed
{
    public function __construct()
    {
        parent::__construct('http_error', 401, 'You were signed out. Sign in again to carry on.');
    }

    public function render(Request $request): Response
    {
        app(TokenStore::class)->forget();

        return redirect()->guest(route('login'))->with('status', $this->getMessage());
    }
}
