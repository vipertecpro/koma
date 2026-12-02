<?php

namespace App\Http\Controllers;

use App\Services\KomaApi;
use Inertia\Inertia;
use Inertia\Response;

class HomeController extends Controller
{
    public function __invoke(KomaApi $api): Response
    {
        return Inertia::render('Home', [
            'api' => $api->status(),
        ]);
    }
}
