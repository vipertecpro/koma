<?php

namespace App\Providers;

use Illuminate\Support\ServiceProvider;
use Native\Mobile\Providers\BiometricsServiceProvider;
use Native\Mobile\Providers\GeolocationServiceProvider;
use Native\Mobile\Providers\ScannerServiceProvider;
use Native\Mobile\Providers\SecureStorageServiceProvider;
use Native\Mobile\UI\NativeUIServiceProvider;
use NativePHP\BackgroundTasks\BackgroundTasksServiceProvider;
use NativePHP\LocalNotifications\LocalNotificationsServiceProvider;

class NativeServiceProvider extends ServiceProvider
{
    /**
     * Register services.
     */
    public function register(): void
    {
        //
    }

    /**
     * Bootstrap services.
     */
    public function boot(): void
    {
        //
    }

    /**
     * The NativePHP plugins to enable.
     *
     * Only plugins listed here will be compiled into your native builds.
     * This is a security measure to prevent transitive dependencies from
     * automatically registering plugins without your explicit consent.
     *
     * @return array<int, class-string<ServiceProvider>>
     */
    public function plugins(): array
    {
        return [
            NativeUIServiceProvider::class,
            // Keychain / Keystore for the sign-in token and the app lock (App\Services\TokenStore, AppLock).
            SecureStorageServiceProvider::class,
            // The 推し's birthday each year, and episode days (App\Services\Reminders).
            LocalNotificationsServiceProvider::class,
            // Checks for tomorrow's episodes while the app is closed (`koma:remind`).
            BackgroundTasksServiceProvider::class,
            // How far a fan is from a real place in the story, worked out on the phone.
            GeolocationServiceProvider::class,
            // Reads a fan card's QR code.
            ScannerServiceProvider::class,
            // Face ID / fingerprint for the app lock.
            BiometricsServiceProvider::class,
        ];
    }
}
