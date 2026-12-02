<?php

namespace App\Http\Middleware;

use App\Services\TokenStore;
use Closure;
use Illuminate\Http\Request;
use Symfony\Component\HttpFoundation\Response;

/** Screens that need an account send guests to sign in, then back to where they were going. */
class RequireSignIn
{
    public function __construct(private readonly TokenStore $tokens) {}

    public function handle(Request $request, Closure $next): Response
    {
        if ($this->tokens->get() === null) {
            return redirect()->guest(route('login'));
        }

        return $next($request);
    }
}
