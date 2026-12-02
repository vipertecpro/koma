<?php

use App\Exceptions\Api\ApiFailed;
use App\Services\KomaApi;
use App\Services\Reminders;
use App\Services\TokenStore;
use Illuminate\Foundation\Inspiring;
use Illuminate\Support\Facades\Artisan;
use Illuminate\Support\Facades\Schedule;

Artisan::command('inspire', function () {
    $this->comment(Inspiring::quote());
})->purpose('Display an inspiring quote');

// Runs while the app is closed: on Android about every six hours, on iOS when the system
// chooses (often overnight). Sets a reminder for each episode expected in the next day and a half.
Artisan::command('koma:remind', function (KomaApi $api, Reminders $reminders, TokenStore $tokens) {
    if ($tokens->get() === null) {
        return;
    }

    try {
        $set = $reminders->episodes($api->upcoming(), now()->getTimestamp());
    } catch (ApiFailed) {
        // Offline or signed out: the next run tries again.
        return;
    }

    $this->info("{$set} episode reminders set.");
})->purpose('Set reminders for episodes expected soon');

Schedule::command('koma:remind')->everySixHours()->onAnyNetwork();
