import { Link, usePage } from '@inertiajs/react';
import { Wordmark } from '@koma/ui';
import type { ReactNode } from 'react';

import type { SharedProps } from '@/types';

export default function SiteLayout({ children }: { children: ReactNode }) {
    const { version, repository, auth } = usePage<SharedProps>().props;

    return (
        <div className="flex min-h-dvh flex-col">
            <header className="sticky top-0 z-20 border-b-[2.5px] border-ink bg-sheet pt-[env(safe-area-inset-top)]">
                <div className="mx-auto flex min-h-14 max-w-6xl items-center gap-6 px-[max(16px,env(safe-area-inset-left))]">
                    <Link href="/" aria-label="Koma home" className="no-underline">
                        <Wordmark size={24} />
                    </Link>
                    <nav aria-label="Main" className="ml-auto flex items-center gap-1 text-sm font-medium">
                        <Link
                            href="/series"
                            className="px-3 py-2 text-pencil no-underline hover:bg-marker hover:text-on-marker"
                        >
                            Series
                        </Link>
                        <Link
                            href="/design"
                            className="hidden px-3 py-2 text-pencil no-underline hover:bg-marker hover:text-on-marker sm:inline"
                        >
                            Design system
                        </Link>
                        <a
                            href={repository}
                            className="hidden px-3 py-2 text-pencil no-underline hover:bg-marker hover:text-on-marker sm:inline"
                        >
                            Source
                        </a>
                        {auth.user ? (
                            <Link href="/home" className="k-button ml-2 min-h-9 px-3">
                                Home
                            </Link>
                        ) : (
                            <>
                                <Link
                                    href="/login"
                                    className="px-3 py-2 text-pencil no-underline hover:bg-marker hover:text-on-marker"
                                >
                                    Log in
                                </Link>
                                <Link href="/join" className="k-button k-button--spot ml-1 min-h-9 px-3">
                                    Join
                                </Link>
                            </>
                        )}
                    </nav>
                </div>
            </header>

            <main className="flex-1">{children}</main>

            <footer className="border-t-[2.5px] border-ink">
                <div className="mx-auto flex max-w-6xl flex-wrap items-center justify-between gap-4 px-[max(16px,env(safe-area-inset-left))] py-8 text-sm text-pencil">
                    <span className="font-dot">KOMA v{version} · VOL. 01</span>
                    <span>Built in the open with Laravel for Rust, React and PostgreSQL. MIT licensed.</span>
                </div>
            </footer>
        </div>
    );
}
