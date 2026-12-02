<?php

return [

    /*
    |--------------------------------------------------------------------------
    | Koma API
    |--------------------------------------------------------------------------
    |
    | Koma's Rust backend. This app calls it from PHP, server to server. On a
    | phone that PHP runs on the device itself, so the web view only ever talks
    | to its own app and CORS never comes into it.
    |
    | "ca" is how the API's TLS certificate is checked: a path to a CA bundle
    | (Herd's local CA while developing), or true for the system's CA store.
    | Checking can't be switched off: an empty or false value means true.
    |
    */

    'api' => [
        'url' => env('KOMA_API_URL', 'https://koma.test'),
        'ca' => env('KOMA_API_CA') ?: true,
        'timeout' => (float) env('KOMA_API_TIMEOUT', 3),
    ],

];
