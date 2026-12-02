import { Link, router, usePage } from '@inertiajs/react';
import { Wordmark } from '@koma/ui';
import type { ReactNode } from 'react';

import Icon from './Icon';
import type { IconName } from './Icon';
import type { SharedProps } from '../types';

const tabs: { href: string; label: string; icon: IconName }[] = [
    { href: '/', label: 'Home', icon: 'home' },
    { href: '/series', label: 'Series', icon: 'series' },
    { href: '/me', label: 'Me', icon: 'profile' },
];

/**
 * The signed-in frame: a header with a back button or the wordmark, the page, and a tab bar
 * floating above the home indicator. Every edge keeps clear of the notch through --safe-*.
 */
export default function AppShell({
    title,
    back,
    children,
}: {
    title?: string;
    /** Where Back goes when there's no history to go back to, such as after a cold start. */
    back?: string;
    children: ReactNode;
}) {
    const { url, props } = usePage<SharedProps>();
    const path = url.split('?')[0];
    const isCurrent = (href: string) => (href === '/' ? path === '/' : path === href || path.startsWith(`${href}/`));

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

    return (
        <div className="shell">
            <header className="shell__bar">
                {back !== undefined ? (
                    <button type="button" className="shell__back" onClick={goBack} aria-label="Back">
                        <Icon name="back" />
                    </button>
                ) : title ? null : (
                    <Link href="/" className="shell__home" aria-label="Koma home">
                        <Wordmark size={22} />
                    </Link>
                )}
                {title ? <h1 className="shell__title">{title}</h1> : null}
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
                        aria-current={isCurrent(tab.href) ? 'page' : undefined}
                    >
                        <Icon name={tab.icon} />
                        {tab.label}
                    </Link>
                ))}
            </nav>
        </div>
    );
}
