<?php

namespace App\Http\Controllers;

use App\Exceptions\Api\ApiFailed;
use App\Exceptions\Api\Unauthenticated;
use App\Services\KomaApi;
use App\Services\TokenStore;
use Inertia\Inertia;
use Inertia\Response;

class HomeController extends Controller
{
    public function __invoke(KomaApi $api, TokenStore $tokens): Response
    {
        $status = $api->status();

        return Inertia::render('Home', [
            'api' => $status,
            // Skipped by "Check again", which reloads only `api`.
            'me' => fn () => $status['online'] && $tokens->get() !== null ? $this->me($api) : null,
        ]);
    }

    /**
     * The greeting is a nice-to-have: only a revoked token (back to sign-in) stops the page.
     *
     * @return array<string, mixed>|null
     */
    private function me(KomaApi $api): ?array
    {
        try {
            return $api->me()['me'];
        } catch (Unauthenticated $e) {
            throw $e;
        } catch (ApiFailed) {
            return null;
        }
    }
}
