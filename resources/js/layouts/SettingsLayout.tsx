import { Link, usePage } from '@inertiajs/react';
import type { ReactNode } from 'react';

import AppLayout from '@/layouts/AppLayout';

const tabs = [
    { href: '/settings/profile', label: 'Profile' },
    { href: '/settings/account', label: 'Account' },
    { href: '/settings/security', label: 'Security' },
    { href: '/settings/appearance', label: 'Appearance' },
];

export default function SettingsLayout({ children }: { children: ReactNode }) {
    const url = usePage().url;

    return (
        <AppLayout>
            <h1 className="mb-4 font-display text-4xl">Settings</h1>
            <nav className="k-tabs mb-8" aria-label="Settings">
                {tabs.map((tab) => (
                    <Link
                        key={tab.href}
                        href={tab.href}
                        className="k-tab"
                        aria-current={url.startsWith(tab.href) ? 'page' : undefined}
                    >
                        {tab.label}
                    </Link>
                ))}
            </nav>
            {children}
        </AppLayout>
    );
}
