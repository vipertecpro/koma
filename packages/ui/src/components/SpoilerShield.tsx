import { useState } from 'react';
import type { ReactNode } from 'react';

/**
 * Blurs a spoiler behind a frosted card. Revealing is always a deliberate tap, and until then the
 * hidden content is inert: out of the tab order and the accessibility tree.
 */
export function SpoilerShield({
    label,
    children,
    className = '',
    defaultOpen = false,
}: {
    label: string;
    children: ReactNode;
    className?: string;
    defaultOpen?: boolean;
}) {
    const [open, setOpen] = useState(defaultOpen);

    return (
        <div className={['k-spoiler', className].filter(Boolean).join(' ')} data-open={open}>
            <div className="k-spoiler__content" inert={!open} aria-hidden={!open || undefined}>
                {children}
            </div>
            {open ? null : (
                <div className="k-spoiler__cover">
                    <button type="button" className="k-spoiler__reveal" onClick={() => setOpen(true)}>
                        <span className="k-spoiler__title">Spoilers for {label}</span>
                        <span className="k-spoiler__hint">You haven't reached this yet. Tap to read anyway.</span>
                    </button>
                </div>
            )}
        </div>
    );
}
