import { Form, Head, Link, router, usePage } from '@inertiajs/react';
import { Button, EmptyState, Icon, buttonClass } from '@koma/ui';
import { useState } from 'react';

import ClubTile from '@/components/ClubTile';
import CommunityTabs from '@/components/CommunityTabs';
import SiteLayout from '@/layouts/SiteLayout';
import type { SharedProps } from '@/types';
import type { ClubCard } from '@/types/community';

/** C33: the biggest clubs first, a search by name, and the clubs you're in. */
export default function Index({
    clubs,
    next,
    q,
    mine,
}: {
    clubs: ClubCard[];
    next: string | null;
    q: string;
    mine: ClubCard[];
}) {
    const signedIn = usePage<SharedProps>().props.auth.user !== null;
    const [loading, setLoading] = useState(false);

    return (
        <SiteLayout>
            <Head title="Clubs" />
            <div className="k-page grid max-w-[1040px] grid-cols-1 gap-8 pt-8 sm:pt-12">
                <CommunityTabs />
                <header className="grid gap-4 md:grid-cols-[minmax(0,1fr)_auto] md:items-end">
                    <div>
                        <p className="k-eyebrow">Find your people</p>
                        <h1 className="mt-1 mb-2 text-[clamp(28px,4vw,40px)] leading-tight font-semibold tracking-[-0.03em]">
                            Clubs
                        </h1>
                        <p className="m-0 max-w-prose text-sm text-muted">
                            Fans gathered around a show, a studio or a shared love. Public clubs are open to all;
                            private ones let members in by request.
                        </p>
                    </div>
                    <Link href={signedIn ? '/clubs/new' : '/login'} className={buttonClass('primary')}>
                        <Icon name="plus" size={16} />
                        Start a club
                    </Link>
                </header>

                {mine.length > 0 ? (
                    <section aria-labelledby="mine-heading" className="grid gap-3">
                        <h2 id="mine-heading" className="m-0 text-base font-semibold tracking-tight">
                            Your clubs
                        </h2>
                        <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                            {mine.map((club) => (
                                <ClubTile key={club.slug} club={club} />
                            ))}
                        </div>
                    </section>
                ) : null}

                <section aria-labelledby="all-heading" className="grid gap-3">
                    <div className="flex flex-wrap items-center justify-between gap-3">
                        <h2 id="all-heading" className="m-0 text-base font-semibold tracking-tight">
                            {q ? `Clubs matching “${q}”` : 'Biggest clubs'}
                        </h2>
                        <Form action="/clubs" method="get" className="w-full sm:w-72">
                            <label htmlFor="club-search" className="sr-only">
                                Search clubs
                            </label>
                            <input
                                id="club-search"
                                name="q"
                                type="search"
                                defaultValue={q}
                                placeholder="Search clubs"
                                className="k-input k-input--search h-9 text-sm"
                            />
                        </Form>
                    </div>
                    {clubs.length === 0 ? (
                        <EmptyState title={q ? 'No clubs by that name' : 'No clubs yet'}>
                            {q ? 'Try a shorter search, or start the club yourself.' : 'Be the first to start one.'}
                        </EmptyState>
                    ) : (
                        <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
                            {clubs.map((club) => (
                                <ClubTile key={club.slug} club={club} />
                            ))}
                        </div>
                    )}
                    {next ? (
                        <div className="mt-3 flex justify-center">
                            <Button
                                variant="secondary"
                                disabled={loading}
                                onClick={() =>
                                    router.reload({
                                        only: ['clubs', 'next'],
                                        data: { before: next, q: q || undefined },
                                        onStart: () => setLoading(true),
                                        onFinish: () => setLoading(false),
                                    })
                                }
                            >
                                {loading ? 'Loading…' : 'More clubs'}
                            </Button>
                        </div>
                    ) : null}
                </section>
            </div>
        </SiteLayout>
    );
}
