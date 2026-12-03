import { Link, router, usePage } from '@inertiajs/react';
import { Avatar, Icon, Wordmark, buttonClass } from '@koma/ui';
import type { IconName } from '@koma/ui';
import type { ReactNode } from 'react';

import Flash from '@/components/Flash';
import type { SharedProps } from '@/types';

/**
 * Koma's one shell, for guests and fans alike. A translucent header stays on top while posters
 * scroll under it; on phones the main destinations move to a tab bar within thumb reach, clear
 * of the home indicator. Pages lay out their own width, so heroes can run edge to edge.
 */
export default function AppLayout({ children }: { children: ReactNode }) {
    const { auth } = usePage<SharedProps>().props;
    const url = usePage().url;
    const me = auth.user;

    const isCurrent = (href: string) =>
        url === href || url.startsWith(`${href}/`) || url.startsWith(`${href}?`) ? 'page' : undefined;

    const primary: { href: string; label: string; icon: IconName }[] = [
        ...(me ? [{ href: '/home', label: 'Home', icon: 'home' as const }] : []),
        { href: '/series', label: 'Browse', icon: 'compass' },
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
                        {primary.map((item) => (
                            <Link
                                key={item.href}
                                href={item.href}
                                aria-current={isCurrent(item.href)}
                                className="rounded-md px-3 py-1.5 text-sm font-medium text-muted no-underline transition-colors hover:text-fg aria-[current=page]:text-fg"
                            >
                                {item.label}
                            </Link>
                        ))}
                    </nav>

                    <form
                        action="/series"
                        method="get"
                        role="search"
                        className="ml-auto hidden w-full max-w-72 lg:block"
                    >
                        <label htmlFor="global-search" className="sr-only">
                            Search series
                        </label>
                        <input
                            id="global-search"
                            name="q"
                            type="search"
                            placeholder="Search series"
                            className="k-input k-input--search h-9 text-sm"
                        />
                    </form>

                    <div className="ml-auto flex items-center gap-1 lg:ml-0">
                        <Link
                            href="/series"
                            className={buttonClass('ghost', 'k-button--icon lg:hidden')}
                            aria-label="Search"
                        >
                            <Icon name="search" />
                        </Link>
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

function AccountMenu() {
    const { auth } = usePage<SharedProps>().props;
    const me = auth.user;
    if (!me) {
        return null;
    }

    const links: { href: string; label: string; icon: IconName }[] = [
        { href: `/@${me.handle}`, label: 'Your profile', icon: 'user' },
        { href: `/@${me.handle}/watchlist`, label: 'Watchlist', icon: 'bookmark' },
        { href: '/settings/profile', label: 'Settings', icon: 'settings' },
        ...(me.is_staff ? [{ href: '/desk', label: 'The Desk', icon: 'desk' as const }] : []),
    ];

    return (
        <details className="group relative">
            <summary
                className="flex cursor-pointer list-none items-center rounded-full p-0.5 ring-line-strong transition hover:ring-2 [&::-webkit-details-marker]:hidden"
                aria-label="Account menu"
            >
                <Avatar src={me.avatar_url} name={me.name} size={32} />
            </summary>
            <div className="absolute right-0 mt-2 w-60 overflow-hidden rounded-lg border border-line bg-surface p-1.5 shadow-[var(--k-shadow-pop)]">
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
            </div>
        </details>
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
