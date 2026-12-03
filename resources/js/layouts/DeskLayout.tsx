import { Link, usePage } from '@inertiajs/react';
import { Avatar, Icon, Logomark, revealCurrent } from '@koma/ui';
import type { IconName } from '@koma/ui';
import type { ReactNode } from 'react';

import Flash from '@/components/Flash';
import type { SharedProps } from '@/types';

const sections: { href: string; label: string; icon: IconName; exact?: boolean }[] = [
    { href: '/desk', label: 'Overview', icon: 'grid', exact: true },
    { href: '/desk/people', label: 'People', icon: 'users' },
    { href: '/desk/posts', label: 'Posts', icon: 'message' },
    { href: '/desk/comments', label: 'Comments', icon: 'list' },
    // track D: messages
    { href: '/desk/conversations', label: 'Conversations', icon: 'mail' },
    // Track A: hashtags.
    { href: '/desk/tags', label: 'Tags', icon: 'link' },
    // Track B (safety): the Proof desk, where reports wait, and the rules that hold things for it.
    { href: '/desk/proofs', label: 'Proof desk', icon: 'flag' },
    { href: '/desk/rules', label: 'Rules', icon: 'filter' },
    { href: '/desk/catalogue', label: 'Catalogue', icon: 'tv' },
    // Track C (community)
    { href: '/desk/clubs', label: 'Clubs', icon: 'users' },
    { href: '/desk/pages', label: 'Pages', icon: 'globe' },
    { href: '/desk/events', label: 'Events', icon: 'calendar' },
    { href: '/desk/roles', label: 'Roles', icon: 'shield' },
    { href: '/desk/audit', label: 'Audit log', icon: 'history' },
];

/**
 * The Desk trades atmosphere for density: a plain sidebar, a page header with the actions on the
 * right, and tight tables. Below md the sidebar folds into a row that scrolls sideways.
 */
export default function DeskLayout({
    title,
    description,
    back,
    actions,
    children,
}: {
    title: string;
    description?: ReactNode;
    back?: { href: string; label: string };
    actions?: ReactNode;
    children: ReactNode;
}) {
    const url = usePage().url;
    const me = usePage<SharedProps>().props.auth.user;
    const current = (section: (typeof sections)[number]) =>
        section.exact
            ? url === section.href
            : url === section.href || url.startsWith(`${section.href}/`) || url.startsWith(`${section.href}?`);

    return (
        <div className="min-h-dvh md:grid md:grid-cols-[232px_minmax(0,1fr)]">
            <a
                href="#desk-main"
                className="sr-only focus:not-sr-only focus:fixed focus:top-3 focus:left-3 focus:z-50 focus:rounded-md focus:bg-surface focus:px-3 focus:py-2"
            >
                Skip to content
            </a>

            <aside className="border-b border-line bg-bg-raised pt-[env(safe-area-inset-top)] md:sticky md:top-0 md:flex md:h-dvh md:flex-col md:border-r md:border-b-0">
                <div className="flex h-14 items-center gap-2.5 px-4 md:px-5">
                    <Link
                        href="/home"
                        aria-label="Back to Koma"
                        className="flex items-center gap-2.5 rounded-sm text-fg no-underline"
                    >
                        <Logomark size={22} />
                        <span className="text-sm font-semibold tracking-tight">The Desk</span>
                    </Link>
                    <span className="k-badge ml-auto">Staff</span>
                </div>

                {/* Track B (safety): nine sections overflow a phone, so scroll the current one into view. */}
                <nav
                    ref={revealCurrent}
                    aria-label="The Desk"
                    className="flex gap-1 overflow-x-auto px-3 pb-2.5 [scrollbar-width:none] md:grid md:content-start md:gap-0.5 md:overflow-visible md:px-3 md:pt-2 md:pb-0"
                >
                    {sections.map((section) => (
                        <Link
                            key={section.href}
                            href={section.href}
                            aria-current={current(section) ? 'page' : undefined}
                            className="flex h-8 shrink-0 items-center gap-2.5 rounded-sm px-2.5 text-sm font-medium text-muted no-underline transition-colors hover:bg-surface-2 hover:text-fg aria-[current=page]:bg-surface-2 aria-[current=page]:text-fg"
                        >
                            <Icon name={section.icon} size={16} className="hidden md:block" />
                            {section.label}
                        </Link>
                    ))}
                </nav>

                <div className="mt-auto hidden border-t border-line p-3 md:block">
                    <Link
                        href="/home"
                        className="flex h-8 items-center gap-2.5 rounded-sm px-2.5 text-sm text-muted no-underline transition-colors hover:bg-surface-2 hover:text-fg"
                    >
                        <Icon name="chevronLeft" size={16} />
                        Back to Koma
                    </Link>
                    {me ? (
                        <div className="mt-2 flex items-center gap-2.5 px-2.5 py-1.5">
                            <Avatar src={me.avatar_url} name={me.name} size={24} />
                            <span className="min-w-0">
                                <span className="block truncate text-[13px] font-medium text-fg">{me.name}</span>
                                <span className="block truncate text-xs text-subtle">@{me.handle}</span>
                            </span>
                        </div>
                    ) : null}
                </div>
            </aside>

            <main id="desk-main" className="min-w-0">
                <div className="mx-auto w-full max-w-[1160px] px-4 pt-6 pb-16 md:px-8 md:pt-8">
                    <header className="mb-6 flex flex-wrap items-end justify-between gap-x-6 gap-y-4 border-b border-line pb-6">
                        <div className="min-w-0">
                            {back ? (
                                <Link
                                    href={back.href}
                                    className="mb-2 inline-flex items-center gap-1 rounded-xs text-sm text-muted no-underline transition-colors hover:text-fg"
                                >
                                    <Icon name="chevronLeft" size={14} />
                                    {back.label}
                                </Link>
                            ) : null}
                            <h1 className="m-0 truncate text-2xl font-semibold tracking-tight">{title}</h1>
                            {description ? (
                                <p className="mt-1.5 mb-0 max-w-2xl text-sm text-muted">{description}</p>
                            ) : null}
                        </div>
                        {actions ? <div className="flex flex-wrap items-center gap-2">{actions}</div> : null}
                    </header>
                    <Flash />
                    {children}
                </div>
            </main>
        </div>
    );
}

/** A person's standing as a small status chip: green while active, amber suspended, red banned. */
export function StandingChip({ standing }: { standing: 'active' | 'suspended' | 'banned' }) {
    if (standing === 'active') {
        return <span className="k-chip k-chip--airing">Active</span>;
    }

    return (
        <span
            className={[
                'k-chip border-transparent',
                standing === 'suspended' ? 'bg-warn-soft text-warn' : 'bg-danger-soft text-danger',
            ].join(' ')}
        >
            {standing === 'suspended' ? 'Suspended' : 'Banned'}
        </span>
    );
}

/** What a Desk table says when it has no rows. */
export function DeskEmpty({ title, children }: { title: string; children?: ReactNode }) {
    return (
        <div className="border-t border-line px-6 py-12 text-center">
            <p className="m-0 text-sm font-medium text-fg">{title}</p>
            {children ? <p className="mx-auto mt-1 mb-0 max-w-sm text-sm text-muted">{children}</p> : null}
        </div>
    );
}

/** The bar under a Desk table: how many rows are shown, and the way to older ones. */
export function DeskTableFooter({ children, action }: { children: ReactNode; action?: ReactNode }) {
    return (
        <div className="flex flex-wrap items-center justify-between gap-3 border-t border-line px-4 py-2.5">
            <p className="m-0 text-xs text-subtle">{children}</p>
            {action}
        </div>
    );
}
