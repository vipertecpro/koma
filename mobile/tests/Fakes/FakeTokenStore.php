<?php

namespace Tests\Fakes;

use App\Services\TokenStore;

/** Keeps the token in memory, so tests never touch SecureStorage or the session. */
class FakeTokenStore extends TokenStore
{
    public function __construct(private ?string $token = null) {}

    public function get(): ?string
    {
        return $this->token;
    }

    public function put(string $token): void
    {
        $this->token = $token;
    }

    public function forget(): void
    {
        $this->token = null;
    }

    public function onDevice(): bool
    {
        return false;
    }
}
