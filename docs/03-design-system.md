# A design system without a UI kit

Koma's look lives in [`packages/ui`](../packages/ui/src), an npm workspace package named `@koma/ui`,
and the website is built from it. Open <https://koma.test/design> to see every part of it working.
The NativePHP app shares the brand (colours, type, radii and each series' colour) but none of the
components: see [One brand, two native apps](#one-brand-two-native-apps).

The idea in one line: **quiet chrome, loud art.** An anime site is full of key art and characters,
and they bring more colour than any interface should. So the interface steps back, surfaces rise
in small steps, borders are hairlines, one accent marks what you can act on, and each series brings
its own colour to its own pages.

## Tokens

The brand is written down once, in [`design/tokens.json`](../design/tokens.json), for both
products. [`tokens.css`](../packages/ui/src/tokens.css) gives the website every colour, font,
radius and duration as a CSS custom property with a `--k-` prefix, and
[`tests/design_tokens.rs`](../tests/design_tokens.rs) fails the moment the two disagree: a token
added, removed or changed in one and not the other. Change the JSON first, then the CSS.

- **Dark is the default.** Key art reads best on a near-black page, the way a cinema dims the house
  lights. Surfaces step up from `--k-bg` through `--k-surface`, `-2` and `-3`.
- **Light follows the system setting**, under `prefers-color-scheme: light`. `data-theme` on
  `<html>` (set from Settings → Appearance) overrides both.
- **One accent**, sakura rose. `--k-accent` is for text and icons, and `--k-accent-fill` is for
  filled buttons, because the shade that reads as text on black is too light to carry white text.
- **Status colours are reserved for status**: airing, warnings, danger.

Components never name a colour; they read tokens, so a theme is only a change of tokens. The Rust
app hands the tokens to Tailwind in [`resources/css/app.css`](../resources/css/app.css):

```css
@theme inline {
    --color-surface: var(--k-surface);
    --color-accent: var(--k-accent);
    --font-mincho: var(--k-font-mincho);
    /* ... */
}
```

so page layouts can write `bg-surface`, `text-accent` or `font-mincho`.

## Every series its own colour

The interesting token is `--k-series`. When the catalogue is imported, the importer decodes each
poster's thumbnail, finds its dominant vivid hue and stores it as `theme_colour`. That code is in
[`src/catalogue/colour.rs`](../src/catalogue/colour.rs), and chapter 06 has more. Its saturation
and lightness are clamped, so every series' colour reads on the dark page.

A page sets the colour once:

```tsx
<div className="k-themed" style={seriesTheme(series.theme_colour)}>
```

and `.k-themed` derives the rest with `color-mix()`: `--k-series-ink` for text, `--k-series-fill`
for the primary button, `--k-series-soft` and `--k-series-line` for washes and outlines. Inside it,
the primary action, progress bars, the episode strip and tab underlines all take the series' hue.
So a Demon Slayer page burns red and a Frieren page goes quiet green, without anyone choosing
colours by hand.

The light theme darkens the series colour for text (`--k-series-ink-mix: 62%`), so a pale yellow
series still passes contrast on white.

## Components in plain CSS, inside a layer

[`components.css`](../packages/ui/src/components.css) styles components with plain classes
(`k-button`, `k-card`, `k-poster`, `k-portrait`, …), so they don't depend on any page's Tailwind
configuration.

One lesson from building it: unlayered CSS always beats Tailwind's utilities, because Tailwind puts
utilities in a cascade layer. Importing the components into the components layer lets a page
adjust a component with a utility:

```css
@import '@koma/ui/components.css' layer(components);
```

## Components

| Component | What it is |
|---|---|
| `Button`, `buttonClass` | Primary, secondary, ghost and danger; `buttonClass` styles Inertia `<Link>`s |
| `Card`, `EmptyState` | The basic surface with an optional header, and the empty state |
| `TextField`, `TextArea`, `SelectField` | Labelled fields with hints and errors wired to `aria-describedby` |
| `Icon` | 50 icons drawn for Koma on a 24-unit grid, 1.75 stroke |
| `Poster` | A series' key art from its original host, or a drawn poster when there is none |
| `Portrait` | A character's art, or their native name lettered vertically in mincho over the series colour |
| `Backdrop`, `Kanji`, `seriesTheme` | A hero's blurred-art wash, the huge outlined native title behind it, and the per-series colour |
| `Progress`, `EpisodeStrip` | Watch progress, and a strip of episodes seen, covered or still ahead |
| `SpoilerShield` | Blurs content and keeps it out of the accessibility tree until revealed |
| `Reaction` | A reaction in the words fans use; the kana is what you see, the meaning is the accessible name |
| `Avatar`, `Wordmark`, `Logomark` | Avatars with tinted initials, and the brand |

## Big characters

Character pages borrow from title cards and character sheets: the portrait large, the name huge,
and the character's native name set vertically behind them in Shippori Mincho as a hairline outline
(`.k-kanji`, `-webkit-text-stroke`). When a character has no art (most minor characters don't),
`Portrait` letters their native name instead, sized with container query units (`cqh`) so the same
component works in a 140-pixel tile and a 420-pixel hero.

## Motion without a library

| Move | How |
|---|---|
| Page changes | `document.startViewTransition`, through `viewTransition()` |
| Reaction pop | The Web Animations API, a 320 ms press and settle |
| Posters and portraits | Fade in when loaded (`data-loaded`), scale slightly on hover |
| The airing dot | A CSS keyframe pulse |

[`motion.ts`](../packages/ui/src/motion.ts) holds the helpers. Every one checks
`prefers-reduced-motion` and does nothing when it's set, and `components.css` turns transitions and
keyframes off too.

## Fonts

Four OFL fonts from Fontsource, self-hosted, so the app makes no requests to a font service. The
Japanese faces are split into many small files by `unicode-range`, so a page only downloads the
glyphs it renders.

| Font | Role |
|---|---|
| Geist | Interface and reading text |
| Geist Mono | Counts, episode numbers, codes |
| Zen Kaku Gothic New | Japanese in running text |
| Shippori Mincho | Native titles and names, set large |

## One brand, two native apps

The website and the app are separate products, and each should feel at home where it runs: a fan
switching between them should recognise Koma at once and never have to relearn it, but the app
shouldn't feel like a web page in a frame, nor the website like a phone screen stretched wide.
So the **brand is shared exactly** and the **experience is native to each**.

**Shared, from `design/tokens.json`:**

- **Colour.** The same dark default and light theme, the same surfaces and text steps, the sakura
  accent (`accent` for text and icons, `accent-fill` behind white `on-accent` text), the status
  colours and 朱. Both follow the system's light or dark setting; the website also lets a fan
  choose in Settings.
- **Type.** The same four families. The website self-hosts them from Fontsource; the app bundles
  the families named in `nativeFonts` with `php artisan native:font`.
- **Shape.** The same corner radii.
- **Each series' colour.** The API sends `theme_colour` with every series. The website sets
  `--k-series` from it; the app merges it into its theme on that series' screens. On light
  backgrounds both darken it for text by the same amount (`series-ink-mix`).
- **Words.** The same names for the same things: 推し, stamps, reactions in the words fans use,
  spoiler shields. An action that is "Follow" on one is never "Subscribe" on the other.

**Native to each:**

| | Website | App |
|---|---|---|
| Getting around | A header with menus, quick search and keyboard shortcuts | A tab bar, navigation stacks with swipe back |
| Lists | Dense grids, hover previews, a few pages of automatic scrolling then a button | Full-width rows, pull to refresh, swipe actions |
| Choices | `<dialog>` sheets and popovers | Native sheets, menus and haptics |
| Icons | Koma's own 50 drawn icons | SF Symbols on iOS, Material Symbols on Android, with the same meanings |
| Text size | Browser zoom | The phone's text size setting |
| Motion | View transitions and the Web Animations API | The platform's own transitions |
| Depth and focus | Shadows, hover states, focus rings | The platform's elevation and focus |

Both honour reduced motion. The tokens listed under `webOnly` (shadows, hover fills, focus rings,
page widths, easing and durations) are the website's half of that table, and the app skips them.

## Artwork

Key art and character art are never copied into Koma. They are shown from where they already live
(MyAnimeList's image CDN for posters, Wikipedia for character art) with `referrerPolicy="no-referrer"`,
and `KOMA_REMOTE_ART=false` turns all remote art off, so every poster and portrait falls back to
the drawn one. [Chapter 06](06-real-catalogue-and-characters.md) explains why.
