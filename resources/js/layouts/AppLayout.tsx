import { Link, router, usePage } from '@inertiajs/react';
import { Avatar, Wordmark } from '@koma/ui';
import type { ReactNode } from 'react';

import Flash from '@/components/Flash';
import Icon from '@/components/Icon';
import type { IconName } from '@/components/Icon';
import type { SharedProps } from '@/types';

/**
 * The signed-in shell. Desktops get a slim rail on the left; phones get a floating tab bar at
 * the bottom, clear of the home indicator. Only features that exist are listed.
 */
export default function AppLayout({ children }: { children: ReactNode }) {
    const { auth } = usePage<SharedProps>().props;
    const url = usePage().url;
    const me = auth.user;

    const items: { href: string; label: string; icon: IconName }[] = [
        { href: '/home', label: 'Home', icon: 'home' },
        { href: '/series', label: 'Series', icon: 'series' },
        ...(me ? [{ href: `/@${me.handle}`, label: 'Profile', icon: 'profile' as const }] : []),
        { href: '/settings/profile', label: 'Settings', icon: 'settings' },
        ...(me?.is_staff ? [{ href: '/desk', label: 'The Desk', icon: 'desk' as const }] : []),
    ];
    const isCurrent = (href: string) => url === href || url.startsWith(`${href}/`) || url.startsWith(`${href}?`);

    return (
        <div className="min-h-dvh lg:grid lg:grid-cols-[240px_1fr]">
            <aside className="sticky top-0 hidden h-dvh flex-col gap-2 border-r-[2.5px] border-ink bg-sheet px-4 py-5 lg:flex">
                <Link href="/home" className="mb-6 no-underline" aria-label="Koma home">
                    <Wordmark size={26} />
                </Link>
                <nav aria-label="Main" className="grid gap-1">
                    {items.map((item) => (
                        <Link
                            key={item.href}
                            href={item.href}
                            aria-current={isCurrent(item.href) ? 'page' : undefined}
                            className="flex items-center gap-3 px-3 py-2.5 font-medium text-pencil no-underline hover:bg-marker hover:text-on-marker aria-[current=page]:bg-ink aria-[current=page]:text-paper"
                        >
                            <Icon name={item.icon} />
                            {item.label}
                        </Link>
                    ))}
                </nav>
                {me ? (
                    <div className="mt-auto flex items-center gap-3 border-t-2 border-raised pt-4">
                        <Avatar src={me.avatar_url} name={me.name} size={36} />
                        <span className="min-w-0 flex-1 truncate text-sm">
                            <b className="block truncate">{me.name}</b>
                            <span className="text-pencil">@{me.handle}</span>
                        </span>
                        <button
                            type="button"
                            onClick={() => router.post('/logout')}
                            className="p-2 text-pencil hover:text-text"
                            aria-label="Log out"
                        >
                            <Icon name="logout" size={20} />
                        </button>
                    </div>
                ) : null}
            </aside>

            <div className="min-w-0">
                <header className="sticky top-0 z-20 flex min-h-14 items-center justify-between border-b-[2.5px] border-ink bg-sheet px-4 pt-[env(safe-area-inset-top)] lg:hidden">
                    <Link href="/home" className="no-underline" aria-label="Koma home">
                        <Wordmark size={22} />
                    </Link>
                    {me ? (
                        <Link href={`/@${me.handle}`} aria-label="Your profile">
                            <Avatar src={me.avatar_url} name={me.name} size={32} />
                        </Link>
                    ) : null}
                </header>

                <main className="mx-auto w-full max-w-3xl px-[max(16px,env(safe-area-inset-left))] py-8 pb-28 lg:pb-12">
                    <Flash />
                    {children}
                </main>

                <nav
                    aria-label="Main"
                    className="fixed inset-x-3 bottom-[max(12px,env(safe-area-inset-bottom))] z-30 flex justify-around rounded-full border-[2.5px] border-ink bg-sheet px-2 py-1.5 shadow-[4px_4px_0_var(--k-ink)] lg:hidden"
                >
                    {items.map((item) => (
                        <Link
                            key={item.href}
                            href={item.href}
                            aria-current={isCurrent(item.href) ? 'page' : undefined}
                            className="grid min-h-11 min-w-11 place-items-center rounded-full px-3 text-pencil no-underline aria-[current=page]:bg-ink aria-[current=page]:text-paper"
                        >
                            <Icon name={item.icon} />
                            <span className="sr-only">{item.label}</span>
                        </Link>
                    ))}
                </nav>
            </div>
        </div>
    );
}
