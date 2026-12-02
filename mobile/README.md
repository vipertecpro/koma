# Koma mobile

This folder is Koma's phone app for iOS and Android. It is a small Laravel (PHP) app built with
[NativePHP Mobile](https://nativephp.com/docs/mobile/4) 4.9. NativePHP puts a PHP runtime inside a
native app, so this Laravel app runs on the phone itself.

The rest of the repository is the web app, built with Laravel for Rust. The two apps share one
design system, `packages/ui` (`@koma/ui`). Its tokens, fonts and React components look the same
in a desktop browser and on a phone.

This is milestone M0, the shell. It has one screen: the Koma wordmark, a welcome line and an
"API status" panel that shows whether the app can reach Koma's Rust API. Each later milestone
adds its own mobile screens here, next to its web pages.

## How a screen gets onto the phone

NativePHP v4 builds native screens by default: SwiftUI on iOS and Jetpack Compose on Android,
described in Blade. Koma's screens are Inertia + React instead, so they can reuse `@koma/ui`.
They run inside a web view that fills the screen.

1. The app opens on `/shell` (`NATIVEPHP_START_URL`). That is the only native screen,
   registered in `routes/mobile.php`. Its view, `resources/views/native/web-shell.blade.php`, is a
   single element:

   ```blade
   <native:webview php src="/" fullscreen />
   ```

   `php` means the web view is served by this app's own Laravel runtime, not a website.
   `fullscreen` lets it reach behind the notch and the home indicator.
   The `<native:webview>` element comes from the `nativephp/mobile-ui` plugin, which is
   registered in `app/Providers/NativeServiceProvider.php`.
2. The web view requests `/`. That is an ordinary route in `routes/web.php`, so the same page
   also works in a desktop browser.
3. `HomeController` asks the Rust API for its status and renders the Inertia page `Home`
   (`resources/js/pages/Home.tsx`).

The shell needs a path of its own. A native route at `/` would answer the web view's request for
`/` with the native screen again instead of the Inertia page.

NativePHP loads `routes/mobile.php` only on a device, in tests and in `native:*` commands. In a
desktop browser `/shell` doesn't exist and `/` is the Inertia page.

## How it talks to the Rust API

The PHP side calls the API, server to server. On a phone that PHP runs on the device, so the
request goes from the phone straight to the API. The web view only ever talks to its own app,
so there is no cross-origin request and no CORS to configure.

`app/Services/KomaApi.php` calls `GET {KOMA_API_URL}/api/v1/meta`. The Rust app answers:

```json
{"app":"Koma","api":"v1","version":"0.1.0","laravel_rust":"0.1.4"}
```

The settings are in `config/koma.php`:

| Key | Meaning |
| --- | --- |
| `KOMA_API_URL` | The Rust app's base URL. Default `https://koma.test`. |
| `KOMA_API_CA` | The CA bundle that signs the API's TLS certificate. Locally that is Herd's CA. Leave it empty to use the system's CA store. Certificate checks can't be switched off. |
| `KOMA_API_TIMEOUT` | Seconds to wait before showing the app as offline. Default 3. |

If the call fails, the page still renders and says why:

- `unreachable`: no connection, a TLS failure or a timeout.
- `http_error`: the API answered with an error status.
- `bad_payload`: the API answered, but not with the JSON above.
- `ca_missing`: the `KOMA_API_CA` file doesn't exist on this machine. On a phone that usually
  means the Mac's Herd path was left in `.env`.

"Check again" reloads only the `api` prop with an Inertia partial reload.

## The design system

`package.json` installs `@koma/ui` from `file:../packages/ui`. `.npmrc` sets `install-links=true`,
so npm copies the package into `node_modules` like a published package and installs its own
dependencies with it, including the `@fontsource` fonts. The app imports three stylesheets and
some components:

```ts
import '@koma/ui/tokens.css';
import '@koma/ui/fonts.css';
import '@koma/ui/components.css';
```

Because it is a copy, changes to `packages/ui` don't show up here until you sync it again:

```bash
npm run ui:sync
```

The app doesn't use Tailwind. Its own CSS, `resources/css/app.css`, only lays out the page. The
colours, fonts and components all come from `@koma/ui`.

## Run it locally in a browser

You need PHP 8.5, Composer, Node 22 or newer, and [Herd](https://herd.laravel.com). From this
folder:

```bash
composer install
cp .env.example .env
php artisan key:generate
php artisan migrate
npm install
npm run build
herd link koma-mobile
herd secure koma-mobile
```

In `.env`, point `KOMA_API_CA` at Herd's CA so PHP trusts `https://koma.test`:

```dotenv
KOMA_API_CA="/Users/<you>/Library/Application Support/Herd/config/valet/CA/LaravelValetCASelfSigned.pem"
```

Start the Rust app from the repository root, then open <https://koma-mobile.test>. The panel
should say "Connected". Stop the Rust app and press "Check again" to see the offline state.

For hot reloading while you edit React code, run `npm run dev` next to Herd.

Checks:

```bash
php artisan test        # feature tests; the API call is faked
npm run types:check     # TypeScript
npm run build           # production assets
```

## Run it on a phone

These steps need Xcode (iOS) or Android Studio (Android). The first command downloads NativePHP's
PHP binaries and generates the native projects in `nativephp/`, which git ignores. Run it again
after upgrading `nativephp/mobile`.

```bash
php artisan native:install both
```

The app ships web-view assets, so build them for the platform before each device build. Then build,
install and launch:

```bash
npm run build -- --mode=ios
php artisan native:run ios          # or: native:run android, after npm run build -- --mode=android
```

`php artisan native:run ios --watch` rebuilds on changes, and `php artisan native:jump` runs the app
in NativePHP's Jump app without a full build. `./native` is a shortcut for the same commands.

Things to know:

- A device build changes the asset paths, so run `npm run build` again before you use the app in
  the browser.
- `.env` is copied into the app, without the secret keys listed in `config/nativephp.php`. A phone
  can't reach `koma.test` or read the Mac's Herd CA, so for a device build set `KOMA_API_URL` to an
  address the phone can reach and leave `KOMA_API_CA` empty.
- With a real version number, a build installed over an older build with the same
  `NATIVEPHP_APP_VERSION_CODE` keeps the old code. Use `NATIVEPHP_APP_VERSION=DEBUG` while you
  iterate, or raise the version code before each install.

The app ID is `com.vipertecpro.koma`, the version 0.1.0.

## Platform limits

These limits come from NativePHP and the phones themselves. Later milestones design around them.

- Android's web view denies the camera and microphone. NativePHP doesn't grant the web view's
  permission request yet, so calls and going live on Android need a small custom NativePHP plugin.
  Until that exists, they stay web-only on Android.
- There is no CallKit on iOS and no call service on Android. An incoming call can't ring like a
  phone call. It reaches a closed app as a push notification that opens it.
- Sockets, calls and camera or microphone capture work only while the app is in the foreground.
  The phone suspends them in the background.
- There are no background uploads, so large uploads have to be chunked and resumable.
- The iOS Simulator has no camera. Calls need a real device.

## What later milestones add

- M1, accounts: sign-in screens using email codes. The sign-in token is kept in NativePHP's
  SecureStorage.
- M2 and M3: the series catalogue, watchlists, the spoiler shield, the feed and posts, all reading
  Koma's `/api/v1`.
- M4, messages: chats. Push notifications go through Firebase to both platforms.
- M5, calls: iOS calls and the Android camera and microphone plugin.
- M6 to M10: reels and stories, live streams, clubs, events, the market, search and settings.
  Deep links such as `/p/{id}` and `/@handle` open the app.
- M11, launch: store builds for the App Store and Google Play.
