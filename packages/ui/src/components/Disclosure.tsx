import { useEffect, useId, useRef, useState } from 'react';
import type { ReactNode } from 'react';

/**
 * A button that shows and hides a panel of links: the disclosure pattern, not an ARIA menu, so the
 * links stay links and Tab moves through them in order. The panel closes on Escape (focus goes
 * back to the button), on a click outside, when focus leaves it, when a link in it is followed
 * (even to the page already open), and when `closeKey` changes: pass the page's URL so going back
 * or forward closes it too.
 */
export function Disclosure({
    trigger,
    label,
    current = false,
    closeKey,
    className = '',
    triggerClassName = '',
    panelClassName = '',
    children,
}: {
    /** What the button shows. */
    trigger: ReactNode;
    /** The button's name, when `trigger` has no text of its own. */
    label?: string;
    /** Marks the button as the current section, as a nav link would be. */
    current?: boolean;
    closeKey?: unknown;
    className?: string;
    triggerClassName?: string;
    panelClassName?: string;
    children: ReactNode;
}) {
    // Opened "at" a key, so a new key closes it without an effect.
    const [openedAt, setOpenedAt] = useState<{ key: unknown } | null>(null);
    const open = openedAt !== null && Object.is(openedAt.key, closeKey);
    const root = useRef<HTMLDivElement>(null);
    const button = useRef<HTMLButtonElement>(null);
    const panel = useId();

    useEffect(() => {
        if (!open) return;

        const onKeyDown = (event: KeyboardEvent) => {
            if (event.key !== 'Escape') return;
            // Safari doesn't focus a clicked button, so focus may be on the page itself.
            const inside = root.current?.contains(document.activeElement) || document.activeElement === document.body;
            setOpenedAt(null);
            if (inside) button.current?.focus();
        };
        const onPointerDown = (event: PointerEvent) => {
            if (!root.current?.contains(event.target as Node)) setOpenedAt(null);
        };
        document.addEventListener('keydown', onKeyDown);
        document.addEventListener('pointerdown', onPointerDown);

        return () => {
            document.removeEventListener('keydown', onKeyDown);
            document.removeEventListener('pointerdown', onPointerDown);
        };
    }, [open]);

    return (
        <div
            ref={root}
            className={['k-disclosure', className].join(' ')}
            onBlur={(event) => {
                const next = event.relatedTarget as Node | null;
                if (open && next && !root.current?.contains(next)) setOpenedAt(null);
            }}
        >
            <button
                ref={button}
                type="button"
                className={triggerClassName}
                aria-expanded={open}
                aria-controls={panel}
                aria-current={current ? 'page' : undefined}
                aria-label={label}
                onClick={() => setOpenedAt(open ? null : { key: closeKey })}
            >
                {trigger}
            </button>
            <div
                id={panel}
                className={['k-disclosure__panel', panelClassName].join(' ')}
                hidden={!open}
                onClick={(event) => {
                    if ((event.target as Element).closest('a')) setOpenedAt(null);
                }}
            >
                {children}
            </div>
        </div>
    );
}
