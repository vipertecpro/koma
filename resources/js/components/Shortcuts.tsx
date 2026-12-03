import { prefersReducedMotion } from '@koma/ui';
import { useEffect, useRef, useState } from 'react';

/**
 * Single-key shortcuts for the Proof desk. A key only counts when no modifier is held and the
 * focus isn't in a text field, so typing a reason never triggers one; Escape is the exception, and
 * leaves the field first. A handler that returns `false` lets the key do what it normally does.
 */
export type Shortcuts = Record<string, (event: KeyboardEvent) => boolean | void>;

function typing(target: EventTarget | null): boolean {
    if (!(target instanceof HTMLElement)) return false;
    if (target.isContentEditable) return true;
    if (target instanceof HTMLTextAreaElement || target instanceof HTMLSelectElement) return true;
    return target instanceof HTMLInputElement && !['radio', 'checkbox', 'button', 'submit'].includes(target.type);
}

export function useShortcuts(shortcuts: Shortcuts): void {
    const latest = useRef(shortcuts);
    latest.current = shortcuts;

    useEffect(() => {
        function onKey(event: KeyboardEvent) {
            if (event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey || event.isComposing) return;
            if (event.key !== 'Escape' && typing(event.target)) return;
            if (event.key === 'Escape' && typing(event.target)) {
                (event.target as HTMLElement).blur();
                event.preventDefault();
                return;
            }
            const run = latest.current[event.key];
            if (run && run(event) !== false) {
                event.preventDefault();
            }
        }

        window.addEventListener('keydown', onKey);
        return () => window.removeEventListener('keydown', onKey);
    }, []);
}

/** Moves focus to an element and brings it into view, smoothly unless motion is reduced. */
export function focusInView(element: HTMLElement | undefined): void {
    if (!element) return;
    element.focus({ preventScroll: true });
    element.scrollIntoView({ block: 'nearest', behavior: prefersReducedMotion() ? 'auto' : 'smooth' });
}

/** The list of keys a page answers to, shown and hidden with "?". */
export function KeyHelp({ keys }: { keys: [string, string][] }) {
    const [open, setOpen] = useState(false);
    useShortcuts({ '?': () => setOpen((shown) => !shown) });

    return (
        <div className="text-xs text-muted">
            <button
                type="button"
                className="k-link-button"
                aria-expanded={open}
                onClick={() => setOpen((shown) => !shown)}
            >
                Keyboard: <kbd className="k-kbd">?</kbd>
            </button>
            {open ? (
                <dl className="k-keys">
                    {keys.map(([key, what]) => (
                        <div key={key}>
                            <dt>
                                <kbd className="k-kbd">{key}</kbd>
                            </dt>
                            <dd>{what}</dd>
                        </div>
                    ))}
                </dl>
            ) : null}
        </div>
    );
}
