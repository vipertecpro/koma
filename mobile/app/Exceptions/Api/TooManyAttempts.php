<?php

namespace App\Exceptions\Api;

/** A 429 from the API's rate limiter. */
class TooManyAttempts extends ApiFailed
{
    public function __construct(public readonly ?int $retryAfter = null)
    {
        $wait = $retryAfter !== null && $retryAfter > 0
            ? "Wait {$retryAfter} seconds and try again."
            : 'Wait a minute and try again.';

        parent::__construct('http_error', 429, "Too many tries. {$wait}");
    }
}
