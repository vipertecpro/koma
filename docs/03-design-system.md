# A design system without a UI kit

Koma's look lives in [`packages/ui`](../packages/ui/src), an npm workspace package named `@koma/ui`.
The web app and the NativePHP mobile app both use it. Open <https://koma.test/design> to see every
part of it working.

The idea in one line: **quiet chrome, loud art.** An anime site is full of key art and characters,
and they bring more colour than any interface should. So the interface steps back, surfaces rise
in small steps, borders are hairlines, one accent marks what you can act on, and each series brings
its own colour to its own pages.

## Tokens

[`tokens.css`](../packages/ui/src/tokens.css) defines every colour, font, radius and duration as a
CSS custom property with a `--k-` prefix.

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
(`k-button`, `k-card`, `k-poster`, `k-portrait`, …). Plain CSS means the mobile app can use them
without sharing the web app's Tailwind configuration.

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

## Artwork

Key art and character art are never copied into Koma. They are shown from where they already live
(MyAnimeList's image CDN for posters, Wikipedia for character art) with `referrerPolicy="no-referrer"`,
and `KOMA_REMOTE_ART=false` turns all remote art off, so every poster and portrait falls back to
the drawn one. [Chapter 06](06-real-catalogue-and-characters.md) explains why.
