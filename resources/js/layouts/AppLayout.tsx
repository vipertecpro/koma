import { Link, router, usePage } from '@inertiajs/react';
import { Avatar, Disclosure, Icon, Wordmark, browseHref, buttonClass, currentBrowseHref } from '@koma/ui';
import type { BrowseParams } from '@koma/ui';
import type { IconName } from '@koma/ui';
import { useEffect } from 'react';
import type { ReactNode } from 'react';

import Flash from '@/components/Flash';
// track D: realtime and messages
import MessagesLink from '@/components/MessagesLink';
import { startRealtime } from '@/realtime';
import { NotificationBell } from '@/components/Notifications';
import QuickSearch from '@/components/QuickSearch';
import type { SharedProps } from '@/types';

/**
 * Koma's one shell, for guests and fans alike. A translucent header stays on top while posters
 * scroll under it; on phones the main destinations move to a tab bar within thumb reach, clear
 * of the home indicator. Pages lay out their own width, so heroes can run edge to edge.
 */
export default function AppLayout({ children }: { children: ReactNode }) {
    const { auth, realtime } = usePage<SharedProps>().props;
    const url = usePage().url;
    const me = auth.user;
    // track D: realtime
    useEffect(() => startRealtime(realtime, me?.id ?? null), [realtime, me?.id]);

    const isCurrent = (href: string) =>
        url === href || url.startsWith(`${href}/`) || url.startsWith(`${href}?`) ? 'page' : undefined;

    const primary: { href: string; label: string; icon: IconName }[] = [
        ...(me ? [{ href: '/home', label: 'Home', icon: 'home' as const }] : []),
        { href: '/series', label: 'Browse', icon: 'compass' },
        // Track C (community)
        { href: '/clubs', label: 'Clubs', icon: 'users' },
        ...(me ? [{ href: `/@${me.handle}/watchlist`, label: 'Watchlist', icon: 'bookmark' as const }] : []),
    ];

    return (
        <div
            className={[
                'flex min-h-dvh flex-col',
                me ? 'pb-[calc(64px+env(safe-area-inset-bottom))] md:pb-0' : '',
            ].join(' ')}
        >
            <a
                href="#main"
                className="sr-only focus:not-sr-only focus:fixed focus:top-3 focus:left-3 focus:z-50 focus:rounded-md focus:bg-surface focus:px-3 focus:py-2"
            >
                Skip to content
            </a>
            <header className="sticky top-0 z-40 border-b border-line bg-[color-mix(in_oklab,var(--k-bg)_80%,transparent)] pt-[env(safe-area-inset-top)] backdrop-blur-xl backdrop-saturate-150">
                <div className="k-page flex h-[var(--k-header)] items-center gap-2 sm:gap-6">
                    <Link href={me ? '/home' : '/'} aria-label="Koma home" className="no-underline">
                        <Wordmark size={18} />
                    </Link>

                    <nav aria-label="Main" className="hidden items-center gap-1 md:flex">
                        {primary.map((item) =>
                            item.href === '/series' ? (
                                <BrowseMenu key={item.href} url={url} />
                            ) : (
                                <Link
                                    key={item.href}
                                    href={item.href}
                                    aria-current={isCurrent(item.href)}
                                    className="rounded-md px-3 py-1.5 text-sm font-medium text-muted no-underline transition-colors hover:text-fg aria-[current=page]:text-fg"
                                >
                                    {item.label}
                                </Link>
                            ),
                        )}
                        {/* Track A: explore. Desktop only; phones reach it through the search icon. */}
                        <Link
                            href="/explore"
                            aria-current={isCurrent('/explore')}
                            className="rounded-md px-3 py-1.5 text-sm font-medium text-muted no-underline transition-colors hover:text-fg aria-[current=page]:text-fg"
                        >
                            Explore
                        </Link>
                    </nav>

                    {/* Track A: quick search across series, characters, fans and tags (docs/15). */}
                    <QuickSearch />

                    <div className="ml-auto flex items-center gap-1 lg:ml-0">
                        {/* Track A: on smaller screens the search icon opens Explore, which has the search box. */}
                        <Link
                            href="/explore"
                            className={buttonClass('ghost', 'k-button--icon lg:hidden')}
                            aria-label="Search and explore"
                        >
                            <Icon name="search" />
                        </Link>
                        {/* track D: messages */}
                        {me ? <MessagesLink /> : null}
                        {me ? (
                            <>
                                <Link
                                    href="/create"
                                    className={buttonClass('primary', 'hidden md:inline-flex', 'sm')}
                                    aria-current={isCurrent('/create')}
                                >
                                    <Icon name="edit" size={15} />
                                    Post
                                </Link>
                                {/* Track A: notifications. */}
                                <NotificationBell current={isCurrent('/notifications')} />
                                <AccountMenu />
                            </>
                        ) : (
                            <>
                                <Link href="/login" className={buttonClass('ghost', '', 'sm')}>
                                    Log in
                                </Link>
                                <Link href="/join" className={buttonClass('primary', '', 'sm')}>
                                    Join Koma
                                </Link>
                            </>
                        )}
                    </div>
                </div>
            </header>

            <main id="main" className="flex-1">
                <Flash />
                {children}
            </main>

            <Footer />

            {me ? (
                <nav
                    aria-label="Main"
                    className="fixed inset-x-0 bottom-0 z-40 grid grid-cols-5 border-t border-line bg-[color-mix(in_oklab,var(--k-bg)_86%,transparent)] pb-[env(safe-area-inset-bottom)] backdrop-blur-xl md:hidden"
                >
                    {[
                        ...primary.slice(0, 2),
                        { href: '/create', label: 'Post', icon: 'plus' as const },
                        ...primary.slice(2),
                        { href: `/@${me.handle}`, label: 'Profile', icon: 'user' as const },
                    ].map((item) => (
                        <Link
                            key={item.href}
                            href={item.href}
                            aria-current={
                                item.href === `/@${me.handle}`
                                    ? url === item.href
                                        ? 'page'
                                        : undefined
                                    : isCurrent(item.href)
                            }
                            className="grid min-h-14 place-items-center gap-0.5 pt-2 pb-1 text-[11px] font-medium text-subtle no-underline aria-[current=page]:text-fg"
                        >
                            {item.href === '/create' ? (
                                <span className="grid h-7 w-11 place-items-center rounded-full bg-[var(--k-accent-fill)] text-[var(--k-on-accent)]">
                                    <Icon name="plus" size={19} strokeWidth={2.2} />
                                </span>
                            ) : (
                                <Icon name={item.icon} size={22} />
                            )}
                            {item.label}
                        </Link>
                    ))}
                </nav>
            ) : null}
        </div>
    );
}

/**
 * Browse, opened from the header on wider screens: every list and filter is a link to `/series`.
 * Phones get the same lists and filters on the Browse page itself.
 */
function BrowseMenu({ url }: { url: string }) {
    const { browse } = usePage<SharedProps>().props;
    const here = currentBrowseHref(url);
    const onBrowse = here !== null;
    const triggerClass =
        'inline-flex items-center gap-1 rounded-md px-3 py-1.5 text-sm font-medium text-muted transition-colors hover:text-fg aria-[current=page]:text-fg aria-expanded:text-fg';

    if (!browse) {
        return (
            <Link
                href="/series"
                aria-current={onBrowse ? 'page' : undefined}
                className={`${triggerClass} no-underline`}
            >
                Browse
            </Link>
        );
    }

    const item = (params: BrowseParams, label: string, hint?: string) => {
        const href = browseHref(params);
        return (
            <li key={href}>
                <Link href={href} aria-current={here === href ? 'page' : undefined}>
                    {label}
                    {hint ? <small>{hint}</small> : null}
                </Link>
            </li>
        );
    };

    return (
        <Disclosure
            trigger={
                <>
                    Browse
                    <Icon name="chevronDown" size={14} />
                </>
            }
            current={onBrowse}
            closeKey={url}
            triggerClassName={`${triggerClass} cursor-pointer border-0 bg-transparent`}
            panelClassName="k-megamenu"
        >
            <div>
                <h3>Lists</h3>
                <ul>{browse.lists.map((list) => item(list.query, list.label))}</ul>
            </div>
            <div>
                <h3>Types</h3>
                <ul>{browse.formats.map((format) => item({ format: format.value }, format.label))}</ul>
                <h3>Origin</h3>
                <ul>{browse.origins.map((origin) => item({ origin: origin.value }, origin.label, origin.hint))}</ul>
            </div>
            <div className="k-megamenu__genres">
                <h3>Genres</h3>
                <ul>{browse.genres.map((genre) => item({ genre }, genre))}</ul>
            </div>
            {/* Where "Request an anime" goes, with its own slice. */}
            <p className="k-megamenu__foot" />
        </Disclosure>
    );
}

function AccountMenu() {
    const { auth } = usePage<SharedProps>().props;
    const url = usePage().url;
    const me = auth.user;
    if (!me) {
        return null;
    }

    const links: { href: string; label: string; icon: IconName }[] = [
        { href: `/@${me.handle}`, label: 'Your profile', icon: 'user' },
        { href: `/@${me.handle}/watchlist`, label: 'Watchlist', icon: 'bookmark' },
        // Track A: saved posts.
        { href: '/saved', label: 'Saved', icon: 'star' },
        // Track C (community)
        { href: '/friends', label: 'Friends', icon: 'users' },
        { href: '/settings/profile', label: 'Settings', icon: 'settings' },
        ...(me.is_staff ? [{ href: '/desk', label: 'The Desk', icon: 'desk' as const }] : []),
    ];

    return (
        <Disclosure
            trigger={<Avatar src={me.avatar_url} name={me.name} size={32} />}
            label="Account menu"
            closeKey={url}
            triggerClassName="flex cursor-pointer items-center rounded-full border-0 bg-transparent p-0.5 ring-line-strong transition hover:ring-2 aria-expanded:ring-2"
            panelClassName="right-0 left-auto w-60 overflow-hidden p-1.5"
        >
            <div className="px-2.5 pt-1.5 pb-2.5">
                <div className="truncate text-sm font-semibold">{me.name}</div>
                <div className="truncate text-xs text-subtle">@{me.handle}</div>
            </div>
            <div className="k-divider my-1" />
            {links.map((link) => (
                <Link
                    key={link.href}
                    href={link.href}
                    className="flex items-center gap-2.5 rounded-md px-2.5 py-2 text-sm text-muted no-underline hover:bg-surface-2 hover:text-fg"
                >
                    <Icon name={link.icon} size={17} />
                    {link.label}
                </Link>
            ))}
            <div className="k-divider my-1" />
            <button
                type="button"
                onClick={() => router.post('/logout')}
                className="flex w-full items-center gap-2.5 rounded-md px-2.5 py-2 text-left text-sm text-muted hover:bg-surface-2 hover:text-fg"
            >
                <Icon name="logout" size={17} />
                Log out
            </button>
        </Disclosure>
    );
}

function Footer() {
    const { version, repository } = usePage<SharedProps>().props;

    return (
        <footer className="mt-24 border-t border-line">
            <div className="k-page grid gap-8 py-10 text-sm text-subtle md:grid-cols-[1fr_2fr]">
                <div className="grid content-start gap-3">
                    <Wordmark size={16} />
                    <p className="m-0 max-w-xs">
                        An open-source home for anime fans. Built with Laravel for Rust, React and PostgreSQL.
                    </p>
                    <p className="m-0 font-mono text-xs">
                        v{version} ·{' '}
                        <a href={repository} className="k-link text-subtle">
                            Source on GitHub
                        </a>{' '}
                        ·{' '}
                        <Link href="/design" className="k-link text-subtle">
                            Design system
                        </Link>
                    </p>
                </div>
                <div className="grid content-start gap-2 md:justify-self-end md:text-right">
                    <span className="k-eyebrow">Data and credits</span>
                    <p className="m-0 max-w-xl">
                        Catalogue from{' '}
                        <a className="k-link text-muted" href="https://github.com/cedya77/anime-offline-database">
                            anime-offline-database
                        </a>{' '}
                        by cedya77 and{' '}
                        <a className="k-link text-muted" href="https://github.com/manami-project">
                            manami-project
                        </a>{' '}
                        (ODbL 1.0). Titles and characters from{' '}
                        <a className="k-link text-muted" href="https://www.wikidata.org">
                            Wikidata
                        </a>{' '}
                        (CC0). Synopses and biographies from{' '}
                        <a className="k-link text-muted" href="https://en.wikipedia.org">
                            Wikipedia
                        </a>{' '}
                        (CC BY-SA 4.0), linked on every page that shows them. Artwork belongs to its creators and is
                        shown from its original host, never copied.
                    </p>
                </div>
            </div>
        </footer>
    );
}
