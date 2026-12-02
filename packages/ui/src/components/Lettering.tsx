import type { CSSProperties, ReactNode } from 'react';

type BalloonKind = 'speech' | 'whisper' | 'shout';

/** A speech balloon. Shouts burst, whispers are dashed: the same rules a letterer follows. */
export function Balloon({
    kind = 'speech',
    className = '',
    children,
}: {
    kind?: BalloonKind;
    className?: string;
    children: ReactNode;
}) {
    const classes = ['k-balloon', kind !== 'speech' && `k-balloon--${kind}`, className].filter(Boolean).join(' ');

    return <div className={classes}>{kind === 'shout' ? <span>{children}</span> : children}</div>;
}

/** Sound-effect lettering. Decorative by default; pass `label` when it carries meaning. */
export function Sfx({
    children,
    size,
    tilt = 0,
    label,
    className = '',
}: {
    children: ReactNode;
    size?: number | string;
    tilt?: number;
    label?: string;
    className?: string;
}) {
    const style: CSSProperties = {
        fontSize: typeof size === 'number' ? `${size}px` : size,
        transform: tilt ? `rotate(${tilt}deg)` : undefined,
    };

    return (
        <span
            className={['k-sfx', className].filter(Boolean).join(' ')}
            style={style}
            aria-hidden={label ? undefined : true}
            aria-label={label}
            role={label ? 'img' : undefined}
        >
            {children}
        </span>
    );
}

/** The KOMA wordmark with its katakana. */
export function Wordmark({ size = 24, className = '' }: { size?: number; className?: string }) {
    return (
        <span className={['k-wordmark', className].filter(Boolean).join(' ')} style={{ fontSize: size }}>
            KOMA <span className="k-wordmark__kana">コマ</span>
        </span>
    );
}

/** Focus lines (shuuchuusen). `burst` plays them once, for a big moment. */
export function FocusLines({ burst = false, className = '' }: { burst?: boolean; className?: string }) {
    return (
        <span
            aria-hidden="true"
            className={['k-focus-lines', burst && 'k-focus-lines--burst', className].filter(Boolean).join(' ')}
        />
    );
}

/** A round avatar: the photo when there is one, otherwise the person's initials. */
export function Avatar({ src, name, size = 40 }: { src?: string | null; name: string; size?: number }) {
    const initials = name
        .split(/\s+/)
        .filter(Boolean)
        .slice(0, 2)
        .map((part) => part[0]?.toUpperCase() ?? '')
        .join('');

    return (
        <span className="k-avatar" style={{ width: size, height: size, fontSize: size * 0.38 }} aria-hidden="true">
            {src ? <img src={src} alt="" loading="lazy" decoding="async" /> : initials}
        </span>
    );
}
