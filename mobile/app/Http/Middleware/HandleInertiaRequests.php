<?php

namespace App\Http\Middleware;

use App\Services\TokenStore;
use Illuminate\Http\Request;
use Inertia\Middleware;

class HandleInertiaRequests extends Middleware
{
    /**
     * The root template that's loaded on the first page visit.
     *
     * @see https://inertiajs.com/server-side-setup#root-template
     *
     * @var string
     */
    protected $rootView = 'app';

    /**
     * Determines the current asset version.
     *
     * @see https://inertiajs.com/asset-versioning
     */
    public function version(Request $request): ?string
    {
        return parent::version($request);
    }

    /**
     * Define the props that are shared by default.
     *
     * @see https://inertiajs.com/shared-data
     *
     * @return array<string, mixed>
     */
    public function share(Request $request): array
    {
        return [
            ...parent::share($request),
            // A one-line note a redirect carries, such as "Signed out."
            'status' => fn () => $request->session()->get('status'),
            // Inside the app (or a `native:jump` session), where the scanner, location and
            // Face ID / fingerprint answer. In a desktop browser those buttons stay hidden.
            'native' => fn () => app(TokenStore::class)->onDevice(),
            // The web app's address: a fan card's QR code points at a profile there.
            'koma_url' => fn () => rtrim((string) config('koma.api.url'), '/'),
        ];
    }
}
