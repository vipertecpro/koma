<?php

use App\Exceptions\Api\InvalidInput;
use App\Exceptions\Api\NotFound;
use App\Exceptions\Api\TooManyAttempts;
use App\Exceptions\Api\Unauthenticated;
use App\Exceptions\Api\Unreachable;
use App\Http\Middleware\HandleInertiaRequests;
use App\Http\Middleware\RedirectIfSignedIn;
use App\Http\Middleware\RequireSignIn;
use App\Http\Middleware\RequireUnlock;
use Illuminate\Foundation\Application;
use Illuminate\Foundation\Configuration\Exceptions;
use Illuminate\Foundation\Configuration\Middleware;
use Illuminate\Http\Request;
use Symfony\Component\HttpFoundation\Response;

return Application::configure(basePath: dirname(__DIR__))
    ->withRouting(
        web: __DIR__.'/../routes/web.php',
        commands: __DIR__.'/../routes/console.php',
        health: '/up',
    )
    ->withMiddleware(function (Middleware $middleware): void {
        $middleware->web(append: [
            HandleInertiaRequests::class,
        ]);

        $middleware->alias([
            'signed-in' => RequireSignIn::class,
            'signed-out' => RedirectIfSignedIn::class,
            'unlocked' => RequireUnlock::class,
        ]);
    })
    ->withExceptions(function (Exceptions $exceptions): void {
        $exceptions->shouldRenderJsonWhen(
            fn (Request $request) => $request->is('api/*') || $request->expectsJson(),
        );

        // Everyday answers from the API, each rendered as a screen. Not worth a log line on a phone.
        $exceptions->dontReport([
            InvalidInput::class,
            NotFound::class,
            TooManyAttempts::class,
            Unauthenticated::class,
            Unreachable::class,
        ]);

        // The token outlives the session, so a form left open for hours can post with a stale
        // CSRF token. Send the fan back to try again instead of showing a 419 page.
        $exceptions->respond(function (Response $response, Throwable $e, Request $request) {
            if ($response->getStatusCode() === 419 && $request->header('X-Inertia')) {
                return back()->with('status', 'That page had expired, so it was refreshed. Try again.');
            }

            return $response;
        });
    })->create();
