/**
 * Koma's motion helpers. Every one uses a browser feature, never a library, and every one
 * does nothing when the person has asked for reduced motion.
 */

export function prefersReducedMotion(): boolean {
    if (typeof window === 'undefined') {
        return false;
    }

    return (
        document.documentElement.hasAttribute('data-reduced-motion') ||
        window.matchMedia('(prefers-reduced-motion: reduce)').matches
    );
}

/**
 * Runs a DOM update inside a View Transition. Elements with `view-transition-name: k-panel-cut`
 * cut in on a diagonal; browsers without the API just apply the update.
 */
export function panelCut(update: () => void): void {
    if (prefersReducedMotion() || typeof document === 'undefined' || !document.startViewTransition) {
        update();
        return;
    }

    document.startViewTransition(update);
}

/** Stamps lettering onto the page with an overshoot, the way a sound effect sits on a panel. */
export function pop(element: Element | null, tilt = -8): void {
    if (!element || prefersReducedMotion() || !('animate' in element)) {
        return;
    }

    element.animate(
        [
            { transform: 'scale(.2) rotate(-24deg)', opacity: 0 },
            { transform: `scale(1) rotate(${tilt}deg)`, opacity: 1 },
        ],
        { duration: 700, easing: getComputedStyle(document.documentElement).getPropertyValue('--k-ease-spring') },
    );
}

/** Peels spoiler tape off to the side. Resolves when the tape is gone. */
export async function peelTape(tape: HTMLElement | null): Promise<void> {
    if (!tape || prefersReducedMotion()) {
        return;
    }

    await tape.animate(
        [{ transform: 'rotate(-6deg) translateX(0)' }, { transform: 'rotate(-14deg) translateX(110%)' }],
        { duration: 520, easing: 'cubic-bezier(.5,0,.2,1)', fill: 'forwards' },
    ).finished;
}
