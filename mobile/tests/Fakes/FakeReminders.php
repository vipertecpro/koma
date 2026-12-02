<?php

namespace Tests\Fakes;

use App\Services\Reminders;

/** Records the reminders a screen asked for, so tests never touch the phone's notifications. */
class FakeReminders extends Reminders
{
    /** @var list<array{character: array<string, mixed>|null, birthday: array<string, mixed>|null}> */
    public array $oshi = [];

    /** @var list<list<array<string, mixed>>> */
    public array $episodes = [];

    public function __construct() {}

    public function oshi(?array $character, ?array $birthday): void
    {
        $this->oshi[] = ['character' => $character, 'birthday' => $birthday];
    }

    public function episodes(array $upcoming, int $now): int
    {
        $this->episodes[] = $upcoming;

        return count($upcoming);
    }
}
