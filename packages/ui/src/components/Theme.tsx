import type { CSSProperties, ReactNode } from 'react';

/**
 * Every series brings its own colour, taken from its key art when the catalogue is imported.
 * `seriesTheme` sets it on a page or section; inside `.k-themed`, primary actions, the native
 * title, progress and tab underlines all mix from it, so one value gives a page its mood.
 */
export function seriesTheme(colour?: string | null): CSSProperties | undefined {
    return colour ? ({ '--k-series': colour } as CSSProperties) : undefined;
}

/**
 * The backdrop behind a series or character hero: the key art blurred into a wash of its own
 * colour, under a faint screentone, fading into the page. Without art it is the colour alone.
 */
export function Backdrop({ src, children }: { src?: string | null; children?: ReactNode }) {
    return (
        <div className="k-backdrop" aria-hidden="true">
            {src ? <img src={src} alt="" referrerPolicy="no-referrer" decoding="async" /> : null}
            {children}
        </div>
    );
}

/** A native title or name set large and vertical behind a hero, as an outline. */
export function Kanji({ children, className = '' }: { children: ReactNode; className?: string }) {
    return (
        <span className={['k-kanji', className].filter(Boolean).join(' ')} aria-hidden="true">
            {children}
        </span>
    );
}
