import { Link, usePage } from '@inertiajs/react';
import { Card, Icon } from '@koma/ui';
import type { IconName } from '@koma/ui';
import { useId } from 'react';
import type { ReactNode } from 'react';

import AppLayout from '@/layouts/AppLayout';

const tabs: { href: string; label: string; icon: IconName }[] = [
    { href: '/settings/profile', label: 'Profile', icon: 'user' },
    { href: '/settings/account', label: 'Account', icon: 'mail' },
    { href: '/settings/security', label: 'Security', icon: 'shield' },
    { href: '/settings/appearance', label: 'Appearance', icon: 'sun' },
    // Track A: notifications.
    { href: '/settings/notifications', label: 'Notifications', icon: 'bell' },
];

// Track A: with five tabs the strip scrolls sideways on a phone, so start it with the current tab
// in view. An instant jump, not an animation.
function showCurrentTab(strip: HTMLDivElement | null) {
    const tab = strip?.querySelector<HTMLElement>('[aria-current="page"]');
    if (!strip || !tab) return;
    const overflow = tab.getBoundingClientRect().right - strip.getBoundingClientRect().right;
    if (overflow > 0) strip.scrollLeft += overflow;
}

/**
 * Settings: a quiet sub-navigation on the left and one column of cards on the right. On phones
 * the sub-navigation turns into tabs above the cards.
 */
export default function SettingsLayout({ children }: { children: ReactNode }) {
    const url = usePage().url;
    const current = (href: string) => (url.startsWith(href) ? 'page' : undefined);

    return (
        <AppLayout>
            <div className="k-page max-w-[960px] pt-8 pb-12 sm:pt-12">
                <header className="mb-6 md:mb-10">
                    <h1 className="m-0 text-2xl font-semibold tracking-tight sm:text-3xl">Settings</h1>
                    <p className="mt-1.5 mb-0 text-sm text-muted">
                        Your profile, sign-in and how Koma looks on this device.
                    </p>
                </header>

                <div className="grid gap-6 md:grid-cols-[184px_minmax(0,1fr)] md:gap-12">
                    <nav aria-label="Settings" className="min-w-0">
                        <div className="k-tabs md:hidden" ref={showCurrentTab}>
                            {tabs.map((tab) => (
                                <Link key={tab.href} href={tab.href} className="k-tab" aria-current={current(tab.href)}>
                                    {tab.label}
                                </Link>
                            ))}
                        </div>
                        <ul className="sticky top-[calc(var(--k-header)+24px)] m-0 hidden list-none gap-0.5 p-0 md:grid">
                            {tabs.map((tab) => (
                                <li key={tab.href}>
                                    <Link
                                        href={tab.href}
                                        aria-current={current(tab.href)}
                                        className="flex h-9 items-center gap-2.5 rounded-sm px-2.5 text-sm font-medium text-muted no-underline transition-colors hover:bg-surface-2 hover:text-fg aria-[current=page]:bg-surface-2 aria-[current=page]:text-fg"
                                    >
                                        <Icon name={tab.icon} size={16} />
                                        {tab.label}
                                    </Link>
                                </li>
                            ))}
                        </ul>
                    </nav>

                    <div className="grid min-w-0 content-start gap-6">{children}</div>
                </div>
            </div>
        </AppLayout>
    );
}

/**
 * One settings card: a title, a line on what it changes, then its body. Pass `tone="danger"`
 * for the card that holds actions which are hard to undo.
 */
export function SettingsSection({
    title,
    description,
    aside,
    tone,
    children,
}: {
    title: string;
    description?: ReactNode;
    aside?: ReactNode;
    tone?: 'danger';
    children: ReactNode;
}) {
    const id = useId();

    return (
        <Card
            padded={false}
            aria-labelledby={id}
            className={[
                'overflow-hidden',
                tone === 'danger' ? 'border-[color-mix(in_oklab,var(--k-danger)_32%,transparent)]' : '',
            ].join(' ')}
        >
            <header className="flex items-start justify-between gap-4 px-4 pt-5 sm:px-6 sm:pt-6">
                <div className="min-w-0">
                    <h2
                        id={id}
                        className={[
                            'm-0 text-base font-semibold tracking-tight',
                            tone === 'danger' ? 'text-danger' : '',
                        ].join(' ')}
                    >
                        {title}
                    </h2>
                    {description ? <p className="mt-1 mb-0 text-sm text-muted">{description}</p> : null}
                </div>
                {aside}
            </header>
            {children}
        </Card>
    );
}

/** The padded body of a settings card. */
export function SettingsBody({ children, className = '' }: { children: ReactNode; className?: string }) {
    return <div className={['grid gap-4 p-4 sm:p-6', className].join(' ')}>{children}</div>;
}

/** The bar along the foot of a settings card: an optional note on the left, the action on the right. */
export function SettingsFooter({ hint, children }: { hint?: ReactNode; children: ReactNode }) {
    return (
        <div className="flex flex-wrap items-center justify-between gap-3 border-t border-line bg-bg-raised px-4 py-3 sm:px-6">
            <p className="m-0 min-w-0 text-sm text-subtle">{hint}</p>
            <div className="ml-auto flex items-center gap-2">{children}</div>
        </div>
    );
}
