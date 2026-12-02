/**
 * Koma's motion helpers. Every one uses a browser feature, never a library, and every one does
 * nothing when the person has asked for reduced motion.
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

/** Runs a DOM update inside a View Transition where the browser has one; otherwise just applies it. */
export function viewTransition(update: () => void): void {
    if (prefersReducedMotion() || typeof document === 'undefined' || !document.startViewTransition) {
        update();
        return;
    }

    document.startViewTransition(update);
}

/** A small press-and-settle, for toggles like reactions that should feel acknowledged. */
export function pop(element: Element | null): void {
    if (!element || prefersReducedMotion() || !('animate' in element)) {
        return;
    }

    element.animate([{ transform: 'scale(1)' }, { transform: 'scale(1.22)' }, { transform: 'scale(1)' }], {
        duration: 320,
        easing: 'cubic-bezier(0.16, 1, 0.3, 1)',
    });
}
