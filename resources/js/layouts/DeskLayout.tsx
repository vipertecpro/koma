import { Link, usePage } from '@inertiajs/react';
import { Wordmark } from '@koma/ui';
import type { ReactNode } from 'react';

import Flash from '@/components/Flash';

const sections = [
    { href: '/desk', label: 'Overview', exact: true },
    { href: '/desk/people', label: 'People' },
    { href: '/desk/catalogue', label: 'Catalogue' },
    { href: '/desk/roles', label: 'Roles' },
    { href: '/desk/audit', label: 'Audit log' },
];

/** The Desk trades atmosphere for density: a plain sidebar, tight tables, keyboard-friendly. */
export default function DeskLayout({
    title,
    actions,
    children,
}: {
    title: string;
    actions?: ReactNode;
    children: ReactNode;
}) {
    const url = usePage().url;
    const current = (section: (typeof sections)[number]) =>
        section.exact
            ? url === section.href
            : url === section.href || url.startsWith(`${section.href}/`) || url.startsWith(`${section.href}?`);

    return (
        <div className="min-h-dvh md:grid md:grid-cols-[210px_1fr]">
            <aside className="border-b-[2.5px] border-ink bg-ink px-4 py-4 text-paper md:sticky md:top-0 md:h-dvh md:border-r-[2.5px] md:border-b-0">
                <Link href="/home" className="no-underline [&_.k-wordmark]:text-paper" aria-label="Back to Koma">
                    <Wordmark size={20} />
                </Link>
                <p className="mt-1 font-dot text-xs tracking-widest opacity-70">THE DESK · 編集部</p>
                <nav aria-label="The Desk" className="mt-5 flex gap-1 overflow-x-auto md:grid">
                    {sections.map((section) => (
                        <Link
                            key={section.href}
                            href={section.href}
                            aria-current={current(section) ? 'page' : undefined}
                            className="shrink-0 px-3 py-2 text-sm font-medium text-paper/75 no-underline hover:text-paper aria-[current=page]:bg-marker aria-[current=page]:text-on-marker"
                        >
                            {section.label}
                        </Link>
                    ))}
                </nav>
            </aside>
            <main className="min-w-0 px-[max(16px,env(safe-area-inset-left))] py-6 md:px-8">
                <div className="mb-6 flex flex-wrap items-end justify-between gap-3">
                    <h1 className="font-display text-3xl">{title}</h1>
                    {actions}
                </div>
                <Flash />
                {children}
            </main>
        </div>
    );
}
