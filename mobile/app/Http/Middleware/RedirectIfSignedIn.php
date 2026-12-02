<?php

namespace App\Http\Middleware;

use App\Services\TokenStore;
use Closure;
use Illuminate\Http\Request;
use Symfony\Component\HttpFoundation\Response;

/** The sign-in screen is for guests. Someone already signed in goes to their own profile. */
class RedirectIfSignedIn
{
    public function __construct(private readonly TokenStore $tokens) {}

    public function handle(Request $request, Closure $next): Response
    {
        if ($this->tokens->get() !== null) {
            return redirect()->route('me');
        }

        return $next($request);
    }
}
