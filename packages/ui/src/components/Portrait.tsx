import { useCallback, useState } from 'react';
import type { CSSProperties } from 'react';

/**
 * A character's portrait. With art, the face sits in the top third, where character art puts it.
 * Without art (or with artwork switched off) the character's name becomes the picture: the native
 * name set vertically in mincho over their series' colour, the way a title card would letter it.
 */
export function Portrait({
    name,
    native,
    src,
    colour,
    className = '',
    eager = false,
}: {
    name: string;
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
    const style = (colour ? { '--k-series': colour } : undefined) as CSSProperties | undefined;
    const glyphs = lettering(name, native);

    return (
        <span className={['k-portrait', className].filter(Boolean).join(' ')} style={style}>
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
                <span
                    className="k-portrait__glyphs"
                    data-latin={glyphs.latin}
                    data-count={glyphs.text.length}
                    aria-hidden="true"
                >
                    {glyphs.text}
                </span>
            )}
        </span>
    );
}

/**
 * What to letter: the native name without its separators (up to four characters, so it still
 * reads at card size), or the initials when there is no native name.
 */
export function lettering(name: string, native?: string | null): { text: string; latin: boolean } {
    const compact = (native ?? '').replace(/[\s・·=＝.]/g, '');
    if (compact) {
        return { text: Array.from(compact).slice(0, 4).join(''), latin: false };
    }
    const initials = name
        .split(/\s+/)
        .filter(Boolean)
        .slice(0, 2)
        .map((part) => Array.from(part)[0]?.toUpperCase() ?? '')
        .join('');

    return { text: initials || '?', latin: true };
}
