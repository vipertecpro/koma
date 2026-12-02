import type { ReactNode } from 'react';

/**
 * A series' key visual, drawn from its id: a screentone sky, one of eight scenes, the native
 * title set vertically like a manga cover's logo, and the title lettered on an ink band. The same
 * id always draws the same cover, nothing is stored, and the art is original.
 *
 * Styles are inline (no Tailwind classes), so the mobile app draws the same covers.
 */
export function SeriesCover({
    id,
    title,
    native,
    size = 'md',
}: {
    id: number;
    title: string;
    native?: string | null;
    size?: 'sm' | 'md' | 'lg';
}) {
    const seed = hash(id);
    const accent = seed & 1 ? 'var(--k-spot)' : 'var(--k-marker)';
    const tone = `k-cover-tone-${id}`;
    const width = { sm: 120, md: 200, lg: 300 }[size];
    const lines = wrap(title);

    return (
        <svg
            viewBox="0 0 200 280"
            width={width}
            style={{ display: 'block', height: 'auto', maxWidth: '100%' }}
            role="img"
            aria-label={`Cover art for ${title}`}
        >
            <defs>
                <pattern id={tone} width="6" height="6" patternUnits="userSpaceOnUse">
                    <circle cx="3" cy="3" r={0.9 + (seed % 4) * 0.35} style={{ fill: 'var(--k-ink)' }} opacity=".3" />
                </pattern>
            </defs>
            <rect width="200" height="280" style={{ fill: 'var(--k-sheet)' }} />
            <rect width="200" height="200" fill={`url(#${tone})`} />
            {scene((seed >>> 4) % 8, seed, accent, native)}
            {native ? <NativeTitle text={native} /> : null}
            <rect x="0" y="192" width="200" height="88" style={{ fill: 'var(--k-ink)' }} />
            <line x1="0" y1="192" x2="200" y2="192" style={{ stroke: accent }} strokeWidth="4" />
            {lines.map((line, index) => (
                <text
                    key={index}
                    x="12"
                    y={lines.length === 1 ? 246 : 228 + index * 26}
                    fontSize={line.size}
                    textLength={line.squeeze ? 176 : undefined}
                    lengthAdjust="spacingAndGlyphs"
                    style={{ fill: 'var(--k-paper)', fontFamily: 'var(--k-font-display)' }}
                >
                    {line.text}
                </text>
            ))}
            <rect width="200" height="280" fill="none" style={{ stroke: 'var(--k-ink)' }} strokeWidth="5" />
        </svg>
    );
}

/** How a series' format is written for people: `tv` is "TV", `ova` is "OVA", `movie` is "Movie". */
export function formatName(format: string): string {
    return format === 'movie' ? 'Movie' : format.toUpperCase();
}

/** The eight scenes. Each is a few shapes in ink, paper and one accent colour. */
function scene(kind: number, seed: number, accent: string, native?: string | null): ReactNode {
    const ink = { stroke: 'var(--k-ink)' };
    const tilt = ((seed >>> 9) % 11) - 5;

    switch (kind) {
        case 0: // sunset over the sea
            return (
                <g>
                    <circle cx="90" cy="120" r="50" style={{ fill: accent, ...ink }} strokeWidth="3" />
                    <rect x="0" y="130" width="200" height="62" style={{ fill: 'var(--k-sheet)' }} />
                    {[140, 152, 166, 182].map((y, index) => (
                        <line
                            key={y}
                            x1={20 + index * 12}
                            y1={y}
                            x2={170 - index * 10}
                            y2={y}
                            style={ink}
                            strokeWidth="2"
                        />
                    ))}
                </g>
            );
        case 1: // mountains under a sun
            return (
                <g>
                    <circle cx="140" cy="62" r="22" style={{ fill: accent, ...ink }} strokeWidth="3" />
                    <path
                        d="M0 192 L60 96 L96 146 L138 88 L200 176 V192Z"
                        style={{ fill: 'var(--k-sheet)', ...ink }}
                        strokeWidth="3"
                    />
                    <path
                        d="M60 96 L48 118 L62 112 L72 124 Z M138 88 L124 112 L140 104 L152 116 Z"
                        style={{ fill: 'var(--k-ink)' }}
                    />
                </g>
            );
        case 2: // focus lines around a burst
            return (
                <g>
                    <g style={ink} strokeWidth="1.3">
                        {Array.from({ length: 28 }, (_, index) => {
                            const angle = (index / 28) * Math.PI * 2 + (seed % 7) / 10;
                            return (
                                <line
                                    key={index}
                                    x1={100 + 34 * Math.cos(angle)}
                                    y1={100 + 34 * Math.sin(angle)}
                                    x2={100 + 190 * Math.cos(angle)}
                                    y2={100 + 190 * Math.sin(angle)}
                                />
                            );
                        })}
                    </g>
                    <path
                        d="M100 62 L110 88 L138 86 L116 104 L126 130 L100 114 L74 130 L84 104 L62 86 L90 88 Z"
                        style={{ fill: accent, ...ink }}
                        strokeWidth="3"
                    />
                </g>
            );
        case 3: // a page of tilted panels
            return (
                <g transform={`rotate(${tilt} 100 100)`} style={ink} strokeWidth="3">
                    <rect x="22" y="26" width="92" height="76" style={{ fill: 'var(--k-sheet)' }} />
                    <rect x="120" y="26" width="58" height="76" style={{ fill: accent }} />
                    <path d="M22 110 H178 V176 H60 Z" style={{ fill: 'var(--k-sheet)' }} />
                    <circle cx="68" cy="64" r="18" style={{ fill: 'var(--k-ink)' }} />
                </g>
            );
        case 4: // a crescent moon and stars
            return (
                <g>
                    <rect width="200" height="192" style={{ fill: 'var(--k-ink)' }} opacity=".82" />
                    <path d="M130 40 A46 46 0 1 0 156 128 A36 36 0 1 1 130 40 Z" style={{ fill: accent }} />
                    {[
                        [36, 40, 3],
                        [62, 92, 2],
                        [30, 140, 2.5],
                        [96, 30, 2],
                        [82, 160, 3],
                    ].map(([x, y, r]) => (
                        <circle key={`${x}-${y}`} cx={x} cy={y} r={r} style={{ fill: 'var(--k-paper)' }} />
                    ))}
                </g>
            );
        case 5: // speed lines and a racing shape
            return (
                <g>
                    {Array.from({ length: 14 }, (_, index) => (
                        <line
                            key={index}
                            x1={(index * 37) % 60}
                            y1={20 + index * 12}
                            x2={200}
                            y2={20 + index * 12}
                            style={ink}
                            strokeWidth={index % 3 === 0 ? 2.5 : 1}
                        />
                    ))}
                    <path d="M40 120 L150 74 L170 96 L60 142 Z" style={{ fill: accent, ...ink }} strokeWidth="3" />
                </g>
            );
        case 6: // a city skyline with lit windows
            return (
                <g>
                    <circle cx="150" cy="56" r="24" style={{ fill: 'var(--k-paper)', ...ink }} strokeWidth="3" />
                    {[
                        [8, 110, 34],
                        [44, 80, 30],
                        [76, 124, 28],
                        [106, 66, 36],
                        [144, 104, 26],
                        [172, 132, 24],
                    ].map(([x, top, w]) => (
                        <g key={x}>
                            <rect x={x} y={top} width={w} height={192 - top} style={{ fill: 'var(--k-ink)' }} />
                            {Array.from({ length: Math.floor((192 - top - 12) / 16) }, (_, row) =>
                                (seed >>> (row + x)) & 1 ? (
                                    <rect
                                        key={row}
                                        x={x + 6}
                                        y={top + 8 + row * 16}
                                        width={w - 12}
                                        height="6"
                                        style={{ fill: accent }}
                                    />
                                ) : null,
                            )}
                        </g>
                    ))}
                </g>
            );
        default: // the first character of the title, huge, in outline lettering
            return (
                <g>
                    <circle cx="100" cy="100" r="74" style={{ fill: accent }} opacity=".9" />
                    <text
                        x="100"
                        y="150"
                        textAnchor="middle"
                        fontSize="140"
                        style={{ fill: 'var(--k-paper)', ...ink, fontFamily: 'var(--k-font-sfx)' }}
                        strokeWidth="3"
                        paintOrder="stroke"
                    >
                        {native ? graphemes(native)[0] : '★'}
                    </text>
                </g>
            );
    }
}

/** The native title set top to bottom in a boxed label down the right edge, as manga covers do. */
function NativeTitle({ text }: { text: string }) {
    const characters = graphemes(text).slice(0, 11);
    const size = Math.min(15, Math.floor(158 / characters.length));
    const height = characters.length * size + 12;

    return (
        <g>
            <rect
                x={176 - size}
                y="10"
                width={size + 14}
                height={height}
                style={{ fill: 'var(--k-paper)', stroke: 'var(--k-ink)' }}
                strokeWidth="2.5"
            />
            {characters.map((character, index) => (
                <text
                    key={index}
                    x={183 - size / 2}
                    y={16 + size * (index + 1) - size * 0.12}
                    fontSize={size}
                    textAnchor="middle"
                    style={{ fill: 'var(--k-ink)', fontFamily: 'var(--k-font-text)', fontWeight: 900 }}
                >
                    {character}
                </text>
            ))}
        </g>
    );
}

/**
 * Splits the title over at most two lines and picks a size that fits the 176-unit band.
 * Dela Gothic One averages about 0.64 em per character; anything still too wide is squeezed.
 */
function wrap(title: string): { text: string; size: number; squeeze: boolean }[] {
    const fit = (text: string) => {
        const size = Math.max(13, Math.min(22, Math.floor(176 / (text.length * 0.64))));
        return { text, size, squeeze: text.length * 0.64 * size > 176 };
    };
    if (title.length <= 14) return [fit(title)];

    const words = title.split(' ');
    let first = '';
    while (words.length > 1 && `${first} ${words[0]}`.trim().length <= Math.ceil(title.length / 2) + 3) {
        first = `${first} ${words.shift()}`.trim();
    }
    if (!first) first = words.shift() ?? '';
    const lines = [first, words.join(' ')].filter(Boolean).map(fit);
    const size = Math.min(...lines.map((line) => line.size));

    return lines.map((line) => ({ ...line, size, squeeze: line.text.length * 0.64 * size > 176 }));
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
