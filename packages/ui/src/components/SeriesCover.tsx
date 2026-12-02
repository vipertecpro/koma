import { useCallback, useState } from 'react';
import type { CSSProperties, ReactNode } from 'react';

/**
 * A series' poster. Imported series link to their key art on its original host; when a series has
 * none, artwork is switched off, or the image fails to load, we draw one from its id instead, so
 * a grid never shows a broken image.
 */
export function Poster({
    id,
    title,
    native,
    src,
    colour,
    className = '',
    eager = false,
}: {
    id: number;
    title: string;
    native?: string | null;
    src?: string | null;
    colour?: string | null;
    className?: string;
    eager?: boolean;
}) {
    const [state, setState] = useState<'loading' | 'loaded' | 'failed'>('loading');
    const image = useCallback((element: HTMLImageElement | null) => {
        if (element?.complete && element.naturalWidth > 0) {
            setState('loaded');
        }
    }, []);
    const style = (colour ? { '--k-poster-colour': colour } : undefined) as CSSProperties | undefined;

    return (
        <span className={['k-poster', className].filter(Boolean).join(' ')} style={style}>
            {src && state !== 'failed' ? (
                <img
                    ref={image}
                    src={src}
                    alt=""
                    referrerPolicy="no-referrer"
                    loading={eager ? 'eager' : 'lazy'}
                    decoding="async"
                    data-loaded={state === 'loaded'}
                    onLoad={() => setState('loaded')}
                    onError={() => setState('failed')}
                />
            ) : (
                <SeriesCover id={id} title={title} native={native} />
            )}
        </span>
    );
}

/**
 * The drawn poster: a dusk gradient in one of eight hues, one of six quiet compositions, the
 * native title set vertically in mincho, and the title along the foot. The same id always draws
 * the same poster and nothing is stored. Styles are inline so the mobile app draws it too.
 */
export function SeriesCover({ id, title, native }: { id: number; title: string; native?: string | null }) {
    const seed = hash(id);
    const hue = HUES[seed % HUES.length];
    const key = `k-cover-${id}`;
    const lines = wrap(title);
    const lineHeight = lines[0].size * 1.12;
    const top = 284 - lineHeight * (lines.length - 1);

    return (
        <svg
            viewBox="0 0 200 300"
            preserveAspectRatio="xMidYMid slice"
            style={{ display: 'block', width: '100%', height: '100%' }}
            role="img"
            aria-label={`Poster for ${title}`}
        >
            <defs>
                <linearGradient id={`${key}-sky`} x1="0" y1="0" x2="0.35" y2="1">
                    <stop offset="0" stopColor={`hsl(${hue} 42% 34%)`} />
                    <stop offset="0.62" stopColor={`hsl(${(hue + 18) % 360} 38% 16%)`} />
                    <stop offset="1" stopColor={`hsl(${(hue + 24) % 360} 30% 8%)`} />
                </linearGradient>
                <linearGradient id={`${key}-glow`} x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0" stopColor={`hsl(${(hue + 340) % 360} 85% 74%)`} />
                    <stop offset="1" stopColor={`hsl(${hue} 70% 52%)`} />
                </linearGradient>
                <linearGradient id={`${key}-foot`} x1="0" y1="0" x2="0" y2="1">
                    <stop offset="0" stopColor="#000" stopOpacity="0" />
                    <stop offset="1" stopColor="#000" stopOpacity="0.78" />
                </linearGradient>
                <pattern id={`${key}-tone`} width="5" height="5" patternUnits="userSpaceOnUse">
                    <circle cx="2.5" cy="2.5" r="0.75" fill="#fff" />
                </pattern>
            </defs>
            <rect width="200" height="300" fill={`url(#${key}-sky)`} />
            {composition((seed >>> 5) % 6, seed, `url(#${key}-glow)`, hue)}
            <rect width="200" height="300" fill={`url(#${key}-tone)`} opacity="0.07" />
            <rect y="150" width="200" height="150" fill={`url(#${key}-foot)`} />
            {native ? <NativeTitle text={native} /> : null}
            {lines.map((line, index) => (
                <text
                    key={index}
                    x="16"
                    y={top + index * lineHeight}
                    fontSize={line.size}
                    style={{
                        fill: '#fff',
                        fontFamily: 'var(--k-font-sans)',
                        fontWeight: 650,
                        letterSpacing: '-0.02em',
                    }}
                >
                    {line.text}
                </text>
            ))}
        </svg>
    );
}

/** Hues that make a good dusk: rose, coral, amber, jade, teal, sky, indigo, violet. */
const HUES = [345, 12, 32, 152, 182, 204, 228, 262];

function composition(kind: number, seed: number, glow: string, hue: number): ReactNode {
    const line = `hsl(${hue} 60% 80%)`;

    switch (kind) {
        case 0: // a low sun on a still horizon
            return (
                <g>
                    <circle cx={70 + (seed % 60)} cy="168" r="58" fill={glow} opacity="0.92" />
                    <rect y="168" width="200" height="132" fill={`hsl(${hue} 34% 10%)`} opacity="0.9" />
                    {[178, 188, 200, 214].map((y, index) => (
                        <line
                            key={y}
                            x1={36 + index * 10}
                            x2={150 - index * 8}
                            y1={y}
                            y2={y}
                            stroke={line}
                            strokeOpacity={0.35 - index * 0.06}
                            strokeWidth="1.4"
                        />
                    ))}
                </g>
            );
        case 1: // ripples
            return (
                <g fill="none" stroke={line}>
                    {[22, 44, 66, 88, 110, 132].map((r, index) => (
                        <circle key={r} cx="132" cy="96" r={r} strokeOpacity={0.5 - index * 0.07} strokeWidth="1.2" />
                    ))}
                    <circle cx="132" cy="96" r="14" fill={glow} stroke="none" />
                </g>
            );
        case 2: // three bands of light at an angle
            return (
                <g transform={`rotate(${-24 - (seed % 12)} 100 150)`} opacity="0.85">
                    <rect x="-40" y="70" width="300" height="22" fill={glow} />
                    <rect x="-40" y="102" width="300" height="8" fill={glow} opacity="0.6" />
                    <rect x="-40" y="120" width="300" height="3" fill={glow} opacity="0.4" />
                </g>
            );
        case 3: // a crescent moon and a few stars
            return (
                <g>
                    <path d="M138 48a44 44 0 1 0 24 80 36 36 0 1 1-24-80z" fill={glow} />
                    {[
                        [34, 40, 1.6],
                        [62, 96, 1.1],
                        [28, 142, 1.3],
                        [92, 30, 1],
                        [76, 170, 1.4],
                        [170, 160, 1],
                    ].map(([x, y, r]) => (
                        <circle key={`${x}-${y}`} cx={x} cy={y} r={r} fill="#fff" opacity="0.8" />
                    ))}
                </g>
            );
        case 4: // ridges fading into haze
            return (
                <g>
                    <circle cx="146" cy="70" r="20" fill={glow} />
                    <path d="M0 170 60 112l30 30 46-56 64 76v138H0z" fill={`hsl(${hue} 30% 22%)`} />
                    <path d="M0 210 44 176l40 22 54-42 62 50v94H0z" fill={`hsl(${hue} 32% 13%)`} />
                </g>
            );
        default: // a halftone sphere, the one nod to screentone
            return (
                <g>
                    {Array.from({ length: 13 }, (_, row) =>
                        Array.from({ length: 13 }, (_, column) => {
                            const x = 46 + column * 9;
                            const y = 46 + row * 9;
                            const distance = Math.hypot(x - 100, y - 100) / 56;
                            const r = distance < 1 ? 3.6 * (1 - distance * 0.85) : 0;
                            return r > 0.3 ? <circle key={`${row}-${column}`} cx={x} cy={y} r={r} fill={glow} /> : null;
                        }),
                    )}
                </g>
            );
    }
}

/** The native title down the right edge, top to bottom, the way Japanese posters set it. */
function NativeTitle({ text }: { text: string }) {
    const characters = graphemes(text).slice(0, 12);
    const size = Math.min(17, Math.floor(180 / characters.length));

    return (
        <g style={{ fontFamily: 'var(--k-font-mincho)', fontWeight: 700 }} fill="#fff" opacity="0.9">
            {characters.map((character, index) => (
                <text key={index} x={182 - size / 2} y={18 + size * (index + 1)} fontSize={size} textAnchor="middle">
                    {character}
                </text>
            ))}
        </g>
    );
}

/** Greedy word wrap into at most three lines at the largest size that fits; the rest is elided. */
function wrap(title: string): { text: string; size: number }[] {
    for (const size of [22, 20, 18, 16]) {
        const lines = greedy(title, Math.floor(168 / (size * 0.56)));
        if (lines.length <= 3) {
            return lines.map((text) => ({ text, size }));
        }
    }

    const lines = greedy(title, Math.floor(168 / (16 * 0.56))).slice(0, 3);
    lines[2] = `${lines[2].replace(/\s*\S*$/, '')}…`;
    return lines.map((text) => ({ text, size: 16 }));
}

function greedy(title: string, width: number): string[] {
    const lines: string[] = [];
    let current = '';

    for (const word of title.split(/\s+/)) {
        if (current && `${current} ${word}`.length > width) {
            lines.push(current);
            current = word;
        } else {
            current = current ? `${current} ${word}` : word;
        }
    }

    return [...lines, current];
}

/** How a series' format is written for people: `tv` is "TV", `ova` is "OVA", `movie` is "Movie". */
export function formatName(format: string): string {
    return format === 'movie' ? 'Movie' : format.toUpperCase();
}

/** The characters a reader sees, so a kanji with a variation selector or an emoji stays whole. */
function graphemes(text: string): string[] {
    return Array.from(new Intl.Segmenter('ja', { granularity: 'grapheme' }).segment(text), (part) => part.segment);
}

function hash(value: number): number {
    let x = Math.imul(value, 2654435761) >>> 0;
    x = (x ^ (x >>> 15)) >>> 0;
    x = Math.imul(x, 2246822519) >>> 0;
    return (x ^ (x >>> 13)) >>> 0;
}
