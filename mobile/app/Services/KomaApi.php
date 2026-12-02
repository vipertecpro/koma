<?php

namespace App\Services;

use Illuminate\Http\Client\ConnectionException;
use Illuminate\Support\Facades\Http;

/**
 * Koma's Rust API, called from PHP. On a phone this PHP runs on the device, so the request
 * goes from the app straight to the API: no browser in between, so no CORS.
 */
class KomaApi
{
    /**
     * Asks the API who it is. Answers what the home screen's status panel shows: the API's
     * versions when it replied as expected, or the reason it couldn't be used.
     *
     * @return array{online: true, url: string, app: string, api: string, version: string, laravelRust: string}|array{online: false, url: string, reason: 'ca_missing'|'unreachable'|'http_error'|'bad_payload', status: int|null}
     */
    public function status(): array
    {
        $url = rtrim((string) config('koma.api.url'), '/');
        $ca = config('koma.api.ca');

        // Guzzle throws on a CA path that isn't there. On a device that's the usual case
        // when the Mac's Herd CA path was left in .env, so say that instead of crashing.
        if (is_string($ca) && ! is_file($ca)) {
            return $this->offline($url, 'ca_missing');
        }

        try {
            $response = Http::baseUrl($url)
                ->acceptJson()
                ->timeout(config('koma.api.timeout'))
                ->withOptions(['verify' => $ca])
                ->get('/api/v1/meta');
        } catch (ConnectionException) {
            return $this->offline($url, 'unreachable');
        }

        if ($response->failed()) {
            return $this->offline($url, 'http_error', $response->status());
        }

        $meta = $response->json();

        foreach (['app', 'api', 'version', 'laravel_rust'] as $key) {
            if (! is_string($meta[$key] ?? null)) {
                return $this->offline($url, 'bad_payload', $response->status());
            }
        }

        return [
            'online' => true,
            'url' => $url,
            'app' => $meta['app'],
            'api' => $meta['api'],
            'version' => $meta['version'],
            'laravelRust' => $meta['laravel_rust'],
        ];
    }

    /**
     * @return array{online: false, url: string, reason: string, status: int|null}
     */
    private function offline(string $url, string $reason, ?int $status = null): array
    {
        return ['online' => false, 'url' => $url, 'reason' => $reason, 'status' => $status];
    }
}
