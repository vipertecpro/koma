<?php

namespace App\Http\Middleware;

use App\Services\AppLock;
use Closure;
use Illuminate\Http\Request;
use Symfony\Component\HttpFoundation\Response;

/**
 * With the app lock on, a fan who stepped away unlocks before the next screen. A full page load
 * (not an Inertia visit) means the app has just been opened, cold or from a notification, so it
 * always asks: the session outlives the app being closed.
 */
class RequireUnlock
{
    public function __construct(private readonly AppLock $lock) {}

    public function handle(Request $request, Closure $next): Response
    {
        if ($request->isMethod('GET') && ! $request->header('X-Inertia')) {
            $this->lock->relock();
        }

        if ($this->lock->locked()) {
            return redirect()->guest(route('locked'));
        }

        $this->lock->touch();

        return $next($request);
    }
}
