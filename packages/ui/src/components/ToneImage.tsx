import { useEffect, useRef, useState } from 'react';
import type { ReactNode } from 'react';

import { prefersReducedMotion } from '../motion';

/**
 * Wraps an image (or inline artwork) so it inks in through growing screentone dots the first
 * time it scrolls into view. It replaces blurry placeholders and never replays on scroll-back.
 */
export function ToneImage({ children, className = '' }: { children: ReactNode; className?: string }) {
    const frame = useRef<HTMLDivElement>(null);
    const [inking, setInking] = useState(false);

    useEffect(() => {
        const element = frame.current;

        if (!element || prefersReducedMotion() || typeof IntersectionObserver === 'undefined') {
            return;
        }

        const observer = new IntersectionObserver(
            (entries) => {
                if (entries.some((entry) => entry.isIntersecting)) {
                    setInking(true);
                    observer.disconnect();
                }
            },
            { threshold: 0.2 },
        );

        observer.observe(element);

        return () => observer.disconnect();
    }, []);

    return (
        <div ref={frame} className={['k-tone-in', className].filter(Boolean).join(' ')} data-inking={inking}>
            {children}
        </div>
    );
}
