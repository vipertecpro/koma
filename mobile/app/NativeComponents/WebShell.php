<?php

namespace App\NativeComponents;

use Illuminate\View\View;
use Native\Mobile\Edge\NativeComponent;

/**
 * The app's only native screen: one web view filling the screen. In php mode the web view
 * is served by this app's own Laravel runtime, so it shows the Inertia + React pages from
 * routes/web.php, with the session, assets and window.Native bridge of the app itself.
 */
class WebShell extends NativeComponent
{
    public function render(): View
    {
        return view('native.web-shell');
    }
}
