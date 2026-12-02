<?php

use App\Http\Controllers\CharacterController;
use App\Http\Controllers\ConnectionController;
use App\Http\Controllers\EpisodeController;
use App\Http\Controllers\FollowController;
use App\Http\Controllers\HomeController;
use App\Http\Controllers\MeController;
use App\Http\Controllers\ProfileController;
use App\Http\Controllers\SeriesController;
use App\Http\Controllers\SessionController;
use App\Http\Controllers\WatchedEpisodeController;
use App\Http\Controllers\WatchlistEntryController;
use Illuminate\Support\Facades\Route;

// Handles are a-z, 0-9, "_" and "." (as on the web app's /@handle pages); series and character
// slugs are kebab-case.
Route::pattern('handle', '[A-Za-z0-9_.]+');
Route::pattern('slug', '[A-Za-z0-9-]+');
Route::pattern('number', '[0-9]{1,5}');

Route::get('/', HomeController::class)->name('home');

Route::middleware('signed-out')->group(function () {
    Route::get('/login', [SessionController::class, 'create'])->name('login');
    Route::post('/login', [SessionController::class, 'store']);
});

Route::middleware('signed-in')->group(function () {
    Route::post('/logout', [SessionController::class, 'destroy'])->name('logout');
    Route::get('/me', [MeController::class, 'show'])->name('me');

    Route::get('/@{handle}', [ProfileController::class, 'show'])->name('profiles.show');
    Route::post('/@{handle}/follow', [FollowController::class, 'store'])->name('follows.store');
    Route::delete('/@{handle}/follow', [FollowController::class, 'destroy'])->name('follows.destroy');
    Route::get('/@{handle}/{direction}', [ConnectionController::class, 'index'])
        ->whereIn('direction', ['followers', 'following'])
        ->name('connections.index');

    Route::get('/series', [SeriesController::class, 'index'])->name('series.index');
    Route::get('/series/{slug}', [SeriesController::class, 'show'])->name('series.show');
    Route::put('/series/{slug}/watchlist', [WatchlistEntryController::class, 'update'])->name('watchlist.update');
    Route::get('/series/{slug}/episodes/{number}', [EpisodeController::class, 'show'])->name('episodes.show');
    Route::post('/series/{slug}/episodes/{number}/watched', [WatchedEpisodeController::class, 'store'])->name('episodes.watched');

    Route::get('/characters/{slug}', [CharacterController::class, 'show'])->name('characters.show');
});
