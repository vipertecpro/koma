<?php

namespace App\Http\Controllers;

use App\Exceptions\Api\ApiFailed;
use App\Exceptions\Api\Unauthenticated;
use App\Services\KomaApi;
use App\Services\TokenStore;
use Closure;
use Inertia\Inertia;
use Inertia\Response;

class HomeController extends Controller
{
    public function __invoke(KomaApi $api, TokenStore $tokens): Response
    {
        $status = $api->status();
        $signedIn = fn () => $status['online'] && $tokens->get() !== null;

        return Inertia::render('Home', [
            'api' => $status,
            // Both skipped by "Check again", which reloads only `api`.
            'me' => fn () => $signedIn() ? $this->unlessFailed(fn () => $api->me()['me']) : null,
            'discover' => fn () => $signedIn() ? $this->unlessFailed(fn () => $api->discover()) : null,
        ]);
    }

    /**
     * The greeting and the rails are nice-to-haves: when one can't load, the screen draws
     * without it. Only a revoked token (back to sign-in) stops the page.
     *
     * @template T
     *
     * @param  Closure(): T  $call
     * @return T|null
     */
    private function unlessFailed(Closure $call): mixed
    {
        try {
            return $call();
        } catch (Unauthenticated $e) {
            throw $e;
        } catch (ApiFailed) {
            return null;
        }
    }
}
