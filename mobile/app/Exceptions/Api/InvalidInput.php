<?php

namespace App\Exceptions\Api;

use Illuminate\Http\Request;
use Symfony\Component\HttpFoundation\Response;

/** A 422, with the API's messages for each field it rejected. */
class InvalidInput extends ApiFailed
{
    /**
     * @param  array<string, list<string>>  $errors
     */
    public function __construct(string $message, public readonly array $errors)
    {
        parent::__construct('http_error', 422, $message);
    }

    public function render(Request $request): Response
    {
        return back()->withErrors($this->errors ?: ['api' => $this->getMessage()]);
    }
}
