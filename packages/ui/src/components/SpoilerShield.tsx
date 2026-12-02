import { useRef, useState } from 'react';
import type { ReactNode } from 'react';

import { peelTape } from '../motion';

/**
 * Covers a spoiler in screentone and tape. Revealing is always a deliberate tap, and the
 * hidden content stays out of the accessibility tree until then.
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
    const tape = useRef<HTMLButtonElement>(null);
    const [open, setOpen] = useState(defaultOpen);

    async function reveal() {
        await peelTape(tape.current);
        setOpen(true);
    }

    return (
        <div className={['k-spoiler', className].filter(Boolean).join(' ')} data-open={open}>
            <div className="k-spoiler__content">{children}</div>
            <div className="k-spoiler__cover k-tone-dense" aria-hidden="true" />
            {open ? null : (
                <button ref={tape} type="button" className="k-spoiler__tape" onClick={reveal}>
                    <span className="k-sfx" aria-hidden="true">
                        ネタバレ注意
                    </span>
                    Spoiler: {label}
                    <span className="k-spoiler__hint">Tap to read</span>
                </button>
            )}
        </div>
    );
}
