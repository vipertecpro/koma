<?php

namespace Tests\Feature;

use App\NativeComponents\WebShell;
use Native\Mobile\Testing\Native;
use Tests\TestCase;

class WebShellTest extends TestCase
{
    public function test_the_start_screen_is_a_full_screen_web_view_of_the_inertia_app(): void
    {
        $this->assertSame('/shell', config('nativephp.start_url'));

        Native::visit('/shell')
            ->assertScreen(WebShell::class)
            ->assertElement('webview', fn (array $node) => ($node['props']['php'] ?? null) === true
                && ($node['props']['src'] ?? null) === '/'
                && ($node['props']['fullscreen'] ?? null) === true);
    }
}
