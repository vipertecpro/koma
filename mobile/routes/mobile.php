<?php

use App\NativeComponents\WebShell;
use Illuminate\Support\Facades\Route;

/*
| Native screens. NativePHP loads this file only on a device, in tests and in native:*
| commands, so the same app in a desktop browser never sees these routes.
|
| M0 has one: a full-screen web view showing the Inertia app from routes/web.php.
| It needs a path of its own. The web view asks PHP for "/", and a native route at
| "/" would answer that request with this screen instead of the Inertia page.
| config/nativephp.php's start_url points the app at it.
*/

Route::native('/shell', WebShell::class);
