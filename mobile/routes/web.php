<?php

use App\Http\Controllers\AppLockController;
use App\Http\Controllers\BirthdayWishController;
use App\Http\Controllers\CharacterController;
use App\Http\Controllers\ConnectionController;
use App\Http\Controllers\EpisodeController;
use App\Http\Controllers\FanCardController;
use App\Http\Controllers\FollowController;
use App\Http\Controllers\HomeController;
use App\Http\Controllers\LockController;
use App\Http\Controllers\MeController;
use App\Http\Controllers\OshiController;
use App\Http\Controllers\PlaceStampController;
use App\Http\Controllers\PostController;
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

Route::get('/', HomeController::class)->middleware('unlocked')->name('home');

Route::middleware('signed-out')->group(function () {
    Route::get('/login', [SessionController::class, 'create'])->name('login');
    Route::post('/login', [SessionController::class, 'store']);
});

Route::middleware('signed-in')->group(function () {
    Route::post('/logout', [SessionController::class, 'destroy'])->name('logout');
    Route::get('/locked', [LockController::class, 'show'])->name('locked');
    Route::post('/unlock', [LockController::class, 'store'])->name('unlock');
});

Route::middleware(['signed-in', 'unlocked'])->group(function () {
    Route::get('/me', [MeController::class, 'show'])->name('me');
    Route::get('/me/card', [FanCardController::class, 'show'])->name('me.card');
    Route::put('/settings/lock', [AppLockController::class, 'update'])->name('settings.lock');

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

    Route::get('/create', [PostController::class, 'create'])->name('posts.create');
    Route::post('/posts', [PostController::class, 'store'])->name('posts.store');
    Route::get('/p/{post}', [PostController::class, 'show'])->whereNumber('post')->name('posts.show');
    Route::delete('/p/{post}', [PostController::class, 'destroy'])->whereNumber('post')->name('posts.destroy');

    Route::get('/characters/{slug}', [CharacterController::class, 'show'])->name('characters.show');
    Route::put('/characters/{slug}/oshi', [OshiController::class, 'update'])->name('oshi.update');
    Route::delete('/characters/{slug}/oshi', [OshiController::class, 'destroy'])->name('oshi.destroy');
    Route::post('/characters/{slug}/wishes', [BirthdayWishController::class, 'store'])->name('wishes.store');
    Route::post('/places/{place}/stamps', [PlaceStampController::class, 'store'])->whereNumber('place')->name('stamps.store');
    Route::delete('/places/{place}/stamps', [PlaceStampController::class, 'destroy'])->whereNumber('place')->name('stamps.destroy');
});
