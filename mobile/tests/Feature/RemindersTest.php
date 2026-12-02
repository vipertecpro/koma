<?php

namespace Tests\Feature;

use App\Services\Reminders;
use Illuminate\Support\Facades\Cache;
use Mockery;
use NativePHP\LocalNotifications\Facades\LocalNotifications;
use NativePHP\LocalNotifications\ScheduledNotification;
use Tests\Fakes\FakeTokenStore;
use Tests\TestCase;

class RemindersTest extends TestCase
{
    /** @var array<string, list<array{0: string, 1: list<mixed>}>> Builder calls, by notification id. */
    private array $calls = [];

    protected function setUp(): void
    {
        parent::setUp();

        Cache::flush();
        $record = function (string $id): ScheduledNotification {
            $this->calls[$id] ??= [];
            $builder = Mockery::mock(ScheduledNotification::class);

            foreach (['title', 'body', 'url', 'delay', 'yearlyOn'] as $method) {
                $builder->shouldReceive($method)->andReturnUsing(function (mixed ...$arguments) use ($id, $method, $builder) {
                    $this->calls[$id][] = [$method, $arguments];

                    return $builder;
                });
            }

            return $builder;
        };

        LocalNotifications::shouldReceive('send')->andReturnUsing($record);
        LocalNotifications::shouldReceive('schedule')->andReturnUsing($record);
        LocalNotifications::shouldReceive('cancel', 'requestPermission');
    }

    public function test_an_episode_is_reminded_once_and_only_within_a_day_and_a_half(): void
    {
        $reminders = $this->onPhone();
        $now = 1_796_000_000;
        $upcoming = [
            ['series' => ['slug' => 'starlight-relay', 'title' => 'Starlight Relay'], 'number' => 9, 'expected_at' => $now + 3600],
            ['series' => ['slug' => 'paper-lantern-club', 'title' => 'Paper Lantern Club'], 'number' => 4, 'expected_at' => $now + 3 * 86400],
        ];

        $this->assertSame(1, $reminders->episodes($upcoming, $now));
        $this->assertSame(0, $reminders->episodes($upcoming, $now + 600));

        $this->assertSame(['episode-starlight-relay-9'], array_keys($this->calls));
        $this->assertContains(['title', ['Starlight Relay · Episode 9']], $this->calls['episode-starlight-relay-9']);
        $this->assertContains(['url', ['/series/starlight-relay/episodes/9']], $this->calls['episode-starlight-relay-9']);
        $this->assertContains(['delay', [3600]], $this->calls['episode-starlight-relay-9']);
    }

    public function test_the_oshi_birthday_repeats_yearly_and_a_leap_day_falls_on_the_28th(): void
    {
        $reminders = $this->onPhone();

        $reminders->oshi(['slug' => 'kaguya-shinomiya', 'name' => 'Kaguya Shinomiya'], ['month' => 1, 'day' => 1]);
        $this->assertContains(['yearlyOn', [1, 1, '09:00']], $this->calls[Reminders::OSHI]);

        // The same 推し again: nothing to change.
        $this->calls = [];
        $reminders->oshi(['slug' => 'kaguya-shinomiya', 'name' => 'Kaguya Shinomiya'], ['month' => 1, 'day' => 1]);
        $this->assertSame([], $this->calls);

        $reminders->oshi(['slug' => 'leap-born', 'name' => 'Leap Born'], ['month' => 2, 'day' => 29]);
        $this->assertContains(['yearlyOn', [2, 28, '09:00']], $this->calls[Reminders::OSHI]);
    }

    public function test_off_the_phone_nothing_is_set(): void
    {
        $reminders = new Reminders(new FakeTokenStore);

        $this->assertSame(0, $reminders->episodes([
            ['series' => ['slug' => 'starlight-relay', 'title' => 'Starlight Relay'], 'number' => 9, 'expected_at' => time()],
        ], time()));
        $reminders->oshi(['slug' => 'kaguya-shinomiya', 'name' => 'Kaguya Shinomiya'], ['month' => 1, 'day' => 1]);

        $this->assertSame([], $this->calls);
    }

    private function onPhone(): Reminders
    {
        return new Reminders(new class extends FakeTokenStore
        {
            public function onDevice(): bool
            {
                return true;
            }
        });
    }
}
