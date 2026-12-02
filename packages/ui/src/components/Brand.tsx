/**
 * Koma's mark: a rounded frame cut into three panels by its gutters, because a koma is a manga
 * panel. The wordmark sets the name in the interface face with the katakana beside it.
 */
export function Logomark({ size = 24 }: { size?: number }) {
    return (
        <svg viewBox="0 0 24 24" width={size} height={size} aria-hidden="true">
            <rect width="24" height="24" rx="6.5" style={{ fill: 'var(--k-accent-fill)' }} />
            <path
                d="M14.6 -1 9.4 25M-1 12.4h12.4"
                style={{ stroke: 'var(--k-bg)' }}
                strokeWidth="2.4"
                strokeLinecap="square"
            />
        </svg>
    );
}

export function Wordmark({
    size = 20,
    kana = true,
    className = '',
}: {
    size?: number;
    kana?: boolean;
    className?: string;
}) {
    return (
        <span className={['k-wordmark', className].filter(Boolean).join(' ')} style={{ fontSize: size }}>
            <Logomark size={Math.round(size * 1.15)} />
            Koma
            {kana ? (
                <span
                    style={{
                        color: 'var(--k-text-3)',
                        fontFamily: 'var(--k-font-jp)',
                        fontSize: '0.62em',
                        fontWeight: 700,
                        letterSpacing: '0.08em',
                    }}
                >
                    コマ
                </span>
            ) : null}
        </span>
    );
}

/** A round avatar: the photo when there is one, otherwise initials on a tint picked from the name. */
export function Avatar({ src, name, size = 40 }: { src?: string | null; name: string; size?: number }) {
    const initials = name
        .split(/\s+/)
        .filter(Boolean)
        .slice(0, 2)
        .map((part) => part[0]?.toUpperCase() ?? '')
        .join('');
    const hue = Array.from(name).reduce((sum, character) => (sum * 31 + (character.codePointAt(0) ?? 0)) % 360, 7);

    return (
        <span
            className="k-avatar"
            style={{
                width: size,
                height: size,
                fontSize: size * 0.38,
                background: src
                    ? undefined
                    : `linear-gradient(135deg, oklch(0.42 0.09 ${hue}), oklch(0.3 0.07 ${(hue + 40) % 360}))`,
                color: src ? undefined : 'oklch(0.94 0.03 ' + hue + ')',
            }}
            aria-hidden="true"
        >
            {src ? <img src={src} alt="" loading="lazy" decoding="async" /> : initials}
        </span>
    );
}
