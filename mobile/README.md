# Koma mobile

This folder is Koma's phone app for iOS and Android. It is a small Laravel (PHP) app built with
[NativePHP Mobile](https://nativephp.com/docs/mobile/4) 4.9. NativePHP puts a PHP runtime inside a
native app, so this Laravel app runs on the phone itself.

The rest of the repository is the web app, built with Laravel for Rust. The two apps share one
design system, `packages/ui` (`@koma/ui`). Its tokens, fonts and React components look the same
in a desktop browser and on a phone.

The app now covers milestones M0 to M2 and posts:

- Home: a greeting, and an "API status" panel that shows whether the app can reach Koma's Rust
  API. Guests see it too, so a phone can check its connection before anyone signs in.
- Sign in, Me (your own profile and account) and other fans' profiles, with Follow and the
  followers and following lists.
- Series: the catalogue with search, a series page with your watchlist entry and its episodes,
  and an episode page whose discussion stays under the spoiler shield until you've seen it.
- 推し, birthdays and pilgrimage: make a character your 推し, wish them a happy birthday on the
  day, see who was born today, stamp the real places a story is set in, and show your fan card.
- Posts: write one with up to four pictures (each with alt text), tag the series and episode,
  mark it as a spoiler, and read posts on episode pages, profiles and Me. Covered spoilers open
  only when you ask.

Every screen except Home and Sign in needs a signed-in fan; guests are sent to Sign in. A tab bar
at the bottom switches between Home, Series and Me. Each later milestone adds its own mobile
screens here, next to its web pages.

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

Every other call sends the fan's token and turns a failed answer into an exception in
`app/Exceptions/Api`, which renders itself: a 401 signs the app out and opens Sign in, a 404
shows "Not found", a 422 puts the API's field errors on the form, a 429 says how long to wait, and
an unreachable API shows the offline page (or, after a button press, a message on the same page).

## Signing in

Sign in posts the email and password to `POST /api/v1/tokens`. For an account with two-step
sign-in on, the API answers with a `code` error, and the form shows a field for the code from the
fan's authenticator app. The API returns a token named after the device ("Koma for iOS", "Koma for
Android" or "Koma mobile (browser)"), and the app sends it as a bearer token from then on.

`app/Services/TokenStore.php` decides where the token lives:

- On a phone, and in `native:jump`, it goes into NativePHP's SecureStorage: the iOS Keychain or
  the Android Keystore. It survives restarts and never sits in a file, the session or the
  database. If the phone refuses to save it, the app revokes the new token and asks the fan to
  try again.
- In a desktop browser there is no SecureStorage, so the token goes into the Laravel session,
  encrypted with `APP_KEY`. A new `APP_KEY` makes old sessions unreadable, which counts as
  signed out.

Signing out revokes the token on the server (`DELETE /api/v1/tokens/current`) and forgets it
here. When any call comes back 401, for example because the token was revoked from the web app,
the app forgets the token too and opens Sign in.

The server never stores the token itself. `src/actions/tokens.rs` creates `koma_` plus 48 random
characters, hands that to the app once and keeps only its SHA-256 hash; each request is matched
by hashing the token it carries. Someone who reads the `api_tokens` table, from a leaked backup
for example, gets hashes that can't be turned back into working tokens. A plain SHA-256 is enough
here because the tokens are long and random, unlike passwords, so there is nothing to guess.

SecureStorage comes from the `nativephp/mobile-secure-storage` plugin, a paid NativePHP plugin
installed from `https://plugins.nativephp.com`. `composer install` needs a NativePHP plugin
licence and the matching Composer credentials for that host. Don't commit those credentials. The
plugin's licence also doesn't allow publishing its code, which is why `vendor/` and `nativephp/`
stay out of git.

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

Because it is a copy, changes to `packages/ui` don't show up here until you sync it again
(`npm install` alone reports "up to date"):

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
Sign in with any fan from the Rust app's seeders.

For hot reloading while you edit React code, run `npm run dev` next to Herd.

Checks:

```bash
php artisan test        # feature tests; API calls are faked with Http::fake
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

## On the phone itself

Five NativePHP plugins carry the parts only a phone can do. They are listed in
[`app/Providers/NativeServiceProvider.php`](app/Providers/NativeServiceProvider.php), and
[docs/07](../docs/07-oshi-birthdays-and-pilgrimage.md) explains the design.

| Plugin | What Koma does with it | Where |
|---|---|---|
| Local notifications | The 推し's birthday every year at 9:00, and new episode days | `app/Services/Reminders.php` |
| Background tasks | `koma:remind` checks for episodes due soon while the app is closed | `routes/console.php` |
| Geolocation | One GPS fix to measure the distance to a story's places, on the phone | `resources/js/components/Bonds.tsx` |
| Scanner | Reads a friend's fan card and opens their profile (Koma links only) | `resources/js/components/ScanButton.tsx` |
| Biometrics | The optional app lock, after ten minutes away | `app/Services/AppLock.php`, `resources/js/pages/Locked.tsx` |

The scanner, location and Face ID answer as events in the web view, through NativePHP's
JavaScript bridge. `package.json` maps `#nativephp` to the bridge in `vendor/`, and
[`resources/js/nativephp.d.ts`](resources/js/nativephp.d.ts) types the parts Koma uses. The bridge
loads on first use, and only inside the app (the shared `native` prop), so a desktop browser never
runs it: there, the location button uses the browser's own location and the scanner and lock stay
hidden.

The premium plugins install from NativePHP's plugin repository with your own credentials, which
Composer keeps in your global `auth.json` (never in this repository).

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
- The iOS Simulator has no camera. Calls and the fan card scanner need a real device.
- iOS runs background tasks when it chooses (often overnight, never in Low Power Mode), so an
  episode reminder can be set late on iOS. Android runs them about every six hours.

## What later milestones add

- M1 and M2 are here: accounts, profiles and follows, then the series catalogue, watchlists and
  the spoiler shield. Editing your profile still happens on the web.
- M3: the feed and posts, and the episode discussions behind the spoiler shield.
- M3 also brings push notifications through Firebase, for what only a server knows (replies,
  new followers). The reminders here stay on the phone.
- M4, messages: chats.
- M5, calls: iOS calls and the Android camera and microphone plugin.
- M6 to M10: reels and stories, live streams, clubs, events, the market, search and settings.
  Deep links such as `/p/{id}` and `/@handle` open the app.
- M11, launch: store builds for the App Store and Google Play.
