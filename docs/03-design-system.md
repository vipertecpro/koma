# A design system without a UI kit

Koma's look lives in [`packages/ui`](../packages/ui/src), an npm workspace package named `@koma/ui`.
The web app and the NativePHP mobile app both use it. Open <https://koma.test/design> to see every
part of it working.

## Tokens

[`tokens.css`](../packages/ui/src/tokens.css) defines every colour, font and line weight as a CSS
custom property with a `--k-` prefix. The light theme sits on `:root`. Dark mode redefines only the
tokens, twice: once under `prefers-color-scheme: dark` (guarded so an explicit light choice wins),
and once under `[data-theme='dark']` for a future in-app switch. Components never name a colour; they
read tokens, so a theme change is only a change of tokens.

The Rust app exposes the tokens to Tailwind in [`resources/css/app.css`](../resources/css/app.css):

```css
@theme inline {
    --color-ink: var(--k-ink);
    --color-spot: var(--k-spot);
    --font-display: var(--k-font-display);
    /* ... */
}
```

so page layouts can write `border-ink`, `text-spot` or `font-display`.

## Components in plain CSS, inside a layer

[`components.css`](../packages/ui/src/components.css) styles components with plain classes
(`k-panel`, `k-balloon`, `k-reaction`, …). Plain CSS means the mobile app can use them without
sharing the web app's Tailwind configuration.

One lesson from building it: unlayered CSS always beats Tailwind's utilities, because Tailwind puts
utilities in a cascade layer. With `components.css` imported plainly, `class="k-panel bg-marker"`
ignored the `bg-marker`. Importing it into the components layer fixed it:

```css
@import '@koma/ui/components.css' layer(components);
```

## Components

| Component | What it is |
|---|---|
| `Panel` | The basic surface: an ink border, no radius, no shadow, optional screentone and caption |
| `Button`, `buttonClass` | A button with a hard offset shadow; `buttonClass` styles Inertia `<Link>`s |
| `Balloon` | Speech, shout (a burst) and whisper (dashed) balloons |
| `Sfx`, `Wordmark` | Sound-effect lettering and the KOMA wordmark |
| `Reaction` | A reaction button. The kana is what you see; the meaning is the accessible name |
| `SpoilerShield` | Screentone and tape; the content stays out of the accessibility tree until revealed |
| `ToneImage` | Inks an image in through growing screentone dots the first time it scrolls into view |
| `FocusLines` | Focus lines around a big moment, optionally as a one-off burst |
| `Timesheet` | A reel scrubber drawn like an animator's timesheet |

## Motion without a library

| Move | How |
|---|---|
| Tone in | `@property --k-tone-r` makes a mask's dot radius animatable, so dots grow from nothing into a solid image |
| Panel cut | `document.startViewTransition` plus a diagonal `clip-path` on `::view-transition-new(k-panel-cut)` |
| Sound-effect pop | The Web Animations API with spring easing written in CSS `linear()` |
| Tape peel | The Web Animations API on transform, awaited before the content is revealed |
| Focus lines | A `repeating-conic-gradient` with a radial mask |

[`motion.ts`](../packages/ui/src/motion.ts) holds the helpers. Every one checks
`prefers-reduced-motion` and does nothing when it's set, and `components.css` turns the keyframe
animations off too.

## Fonts

Five OFL fonts from Fontsource, self-hosted, so the app makes no requests to a font service. The
Japanese faces are split into many small files by `unicode-range`, so a page only downloads the
glyphs it renders.

| Font | Role |
|---|---|
| Dela Gothic One | Headlines and names |
| Rampart One | Sound effects and reactions only |
| Zen Kaku Gothic New | Interface and reading text, Japanese and Latin |
| Yusei Magic | Margin notes, empty states, the red pen |
| DotGothic16 | Episode codes, counters, timestamps |

## Artwork

The line art in [`resources/js/components/art`](../resources/js/components/art) is drawn in SVG with
the theme's ink and paper (`style={{ fill: 'var(--k-sheet)' }}`), so it follows dark mode. Each
drawing creates its own screentone `<pattern>` with a `useId`-based id, so two drawings on one page
never fight over a pattern id.
