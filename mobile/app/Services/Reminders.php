<?php

namespace App\Services;

use Illuminate\Support\Facades\Cache;
use NativePHP\LocalNotifications\Facades\LocalNotifications;

/**
 * The notifications Koma sets on the phone itself: the fan's 推し's birthday every year, and the
 * day the next episode of what they're watching is expected. Nothing goes through a push server,
 * and the server never learns when they're set.
 *
 * Off the phone (Herd, tests) there is nothing to notify, so every call does nothing there.
 * Tests swap this class for Tests\Fakes\FakeReminders.
 */
class Reminders
{
    public const OSHI = 'oshi-birthday';

    /** Episode reminders are set at most this far ahead (seconds), so a dropped series goes quiet. */
    public const EPISODE_HORIZON = 36 * 60 * 60;

    public function __construct(private readonly TokenStore $tokens) {}

    /**
     * Sets the yearly reminder for the 推し's birthday, at 9 in the morning on the phone's clock,
     * or clears it when there is no 推し or no known birthday. Calling it again with the same
     * character and day changes nothing.
     *
     * @param  array{slug: string, name: string}|null  $character
     * @param  array{month: int, day: int}|null  $birthday
     */
    public function oshi(?array $character, ?array $birthday): void
    {
        $set = $character !== null && $birthday !== null
            ? "{$character['slug']}:{$birthday['month']}-{$birthday['day']}"
            : null;

        if (! $this->tokens->onDevice() || Cache::get('reminders.oshi') === $set) {
            return;
        }

        LocalNotifications::cancel(self::OSHI);

        if ($set !== null) {
            // A 29 February birthday is kept on the 28th, as fans do in other years.
            [$month, $day] = [(int) $birthday['month'], min((int) $birthday['day'], $birthday['month'] == 2 ? 28 : 31)];

            LocalNotifications::requestPermission();
            LocalNotifications::schedule(self::OSHI)
                ->title('お誕生日おめでとう')
                ->body("It's {$character['name']}'s birthday today. Wish them a happy birthday on Koma.")
                ->yearlyOn($month, $day, '09:00');
        }

        Cache::forever('reminders.oshi', $set);
    }

    /**
     * Sets a reminder for each episode expected within the next day and a half, once per episode.
     *
     * @param  list<array{series: array{slug: string, title: string}, number: int, expected_at: int}>  $upcoming
     * @return int How many were set.
     */
    public function episodes(array $upcoming, int $now): int
    {
        if (! $this->tokens->onDevice()) {
            return 0;
        }

        $set = 0;

        foreach ($upcoming as $episode) {
            $wait = $episode['expected_at'] - $now;
            $id = "episode-{$episode['series']['slug']}-{$episode['number']}";

            if ($wait > self::EPISODE_HORIZON || ! Cache::add("reminders.{$id}", true, now()->addDays(14))) {
                continue;
            }

            LocalNotifications::send($id)
                ->title("{$episode['series']['title']} · Episode {$episode['number']}")
                ->body('New episode day. It should be out today, and Koma keeps your place.')
                ->url("/series/{$episode['series']['slug']}/episodes/{$episode['number']}")
                ->delay(max(1, $wait));
            $set++;
        }

        return $set;
    }
}
