import { Link, router, usePage } from '@inertiajs/react';
import { Icon, Wordmark } from '@koma/ui';
import type { IconName } from '@koma/ui';
import type { ReactNode } from 'react';
import { useEffect, useState } from 'react';

import type { SharedProps } from '../types';

const tabs: { href: string; label: string; icon: IconName; also?: string }[] = [
    { href: '/', label: 'Home', icon: 'home' },
    // Characters are reached from a series, so they stay under its tab.
    { href: '/series', label: 'Series', icon: 'compass', also: '/characters' },
    { href: '/me', label: 'Me', icon: 'user' },
];

/**
 * The signed-in frame: a translucent header with a back button or the wordmark, the page, and a
 * tab bar floating above the home indicator. Every edge keeps clear of the notch through --safe-*.
 *
 * An `immersive` page (a series, a character) draws its hero under the header: the bar starts
 * clear over the art and frosts over, showing the title, once the hero scrolls away.
 */
export default function AppShell({
    title,
    back,
    action,
    immersive = false,
    children,
}: {
    title?: string;
    /** Where Back goes when there's no history to go back to, such as after a cold start. */
    back?: string;
    /** Something for the header's trailing edge, such as the fan's avatar on Home. */
    action?: ReactNode;
    immersive?: boolean;
    children: ReactNode;
}) {
    const { url, props } = usePage<SharedProps>();
    const scrolled = useScrolledPast(immersive ? 140 : null);
    const path = url.split('?')[0];
    const isCurrent = (href: string, also?: string) =>
        href === '/'
            ? path === '/'
            : [href, also].some((prefix) => prefix && (path === prefix || path.startsWith(`${prefix}/`)));

    function goBack() {
        if (back === undefined) {
            return;
        }

        if (window.history.length > 1) {
            window.history.back();
        } else {
            router.visit(back);
        }
    }

    const solid = !immersive || scrolled;

    return (
        <div className="shell" data-immersive={immersive || undefined}>
            <header className="shell__bar" data-solid={solid}>
                <div className="shell__lead">
                    {back !== undefined ? (
                        <button type="button" className="shell__back" onClick={goBack} aria-label="Back">
                            <Icon name="chevronLeft" size={22} strokeWidth={2} />
                        </button>
                    ) : (
                        <Link href="/" className="shell__home" aria-label="Koma home">
                            <Wordmark size={20} />
                        </Link>
                    )}
                </div>
                {title ? (
                    immersive ? (
                        // The hero below has the page's heading; this is its echo once it scrolls away.
                        <span className="shell__title" aria-hidden="true">
                            {title}
                        </span>
                    ) : (
                        <h1 className="shell__title">{title}</h1>
                    )
                ) : null}
                <div className="shell__trail">{action}</div>
            </header>

            <main className="shell__main">
                {props.status ? (
                    <div role="status" className="k-toast">
                        {props.status}
                    </div>
                ) : null}
                {children}
            </main>

            <nav className="tabbar" aria-label="Main">
                {tabs.map((tab) => (
                    <Link
                        key={tab.href}
                        href={tab.href}
                        className="tabbar__item"
                        aria-current={isCurrent(tab.href, tab.also) ? 'page' : undefined}
                    >
                        <Icon name={tab.icon} size={22} />
                        {tab.label}
                    </Link>
                ))}
            </nav>
        </div>
    );
}

/** Whether the page has scrolled more than `offset` pixels; always false when `offset` is null. */
function useScrolledPast(offset: number | null): boolean {
    const [past, setPast] = useState(false);

    useEffect(() => {
        if (offset === null) {
            return;
        }

        const update = () => setPast(window.scrollY > offset);
        update();
        window.addEventListener('scroll', update, { passive: true });

        return () => window.removeEventListener('scroll', update);
    }, [offset]);

    return offset !== null && past;
}
