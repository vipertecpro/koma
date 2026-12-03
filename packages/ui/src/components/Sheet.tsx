import { useEffect, useId, useRef } from 'react';
import type { ReactNode } from 'react';

import { Icon } from './Icon';

/**
 * A panel over the page: a bottom sheet on phones, a centred card on wider screens. Built on
 * `<dialog>` and `showModal()`, so the browser traps focus inside, closes it on Escape and puts
 * focus back where it was. A click on the dimmed page closes it too, but not a drag that started
 * inside (selecting text, say) and ended outside.
 */
export function Sheet({
    open,
    onClose,
    title,
    children,
}: {
    open: boolean;
    onClose: () => void;
    title: string;
    children: ReactNode;
}) {
    const dialog = useRef<HTMLDialogElement>(null);
    const pressed = useRef<EventTarget | null>(null);
    const heading = useId();

    useEffect(() => {
        const element = dialog.current;
        if (!element) return;
        if (open && !element.open) element.showModal();
        if (!open && element.open) element.close();
    }, [open]);

    return (
        <dialog
            ref={dialog}
            className="k-sheet"
            aria-labelledby={heading}
            onClose={onClose}
            onPointerDown={(event) => {
                pressed.current = event.target;
            }}
            onClick={(event) => {
                if (event.target === event.currentTarget && pressed.current === event.currentTarget) {
                    dialog.current?.close();
                }
            }}
        >
            <div className="k-sheet__body">
                <header className="k-sheet__head">
                    <h2 id={heading}>{title}</h2>
                    <button
                        type="button"
                        className="k-button k-button--ghost k-button--icon"
                        aria-label="Close"
                        onClick={() => dialog.current?.close()}
                    >
                        <Icon name="x" size={18} />
                    </button>
                </header>
                {children}
            </div>
        </dialog>
    );
}
