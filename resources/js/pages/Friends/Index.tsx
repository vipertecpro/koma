import { Deferred, Head, Link, router } from '@inertiajs/react';
import { Button, Card, EmptyState, Icon, buttonClass, formatCount } from '@koma/ui';
import { useState } from 'react';

import PersonRow from '@/components/PersonRow';
import SiteLayout from '@/layouts/SiteLayout';
import type { PersonSummary } from '@/types';

export interface Suggestion {
    person: PersonSummary;
    reason: { kind: 'friends'; count: number } | { kind: 'watching'; series: string; slug: string; count: number };
}

/** C25: people you follow who follow you back, then people you might like to follow. */
export default function Index({
    friends,
    next,
    count,
    suggestions,
}: {
    friends: PersonSummary[];
    next: string | null;
    count: number;
    suggestions?: Suggestion[];
}) {
    const [loading, setLoading] = useState(false);

    return (
        <SiteLayout>
            <Head title="Friends" />
            <div className="k-page grid max-w-[1040px] grid-cols-1 gap-10 pt-8 sm:pt-12 lg:grid-cols-[minmax(0,1fr)_340px]">
                <section aria-labelledby="friends-heading">
                    <p className="k-eyebrow">Follow each other</p>
                    <h1
                        id="friends-heading"
                        className="mt-1 mb-2 text-[clamp(28px,4vw,40px)] leading-tight font-semibold tracking-[-0.03em]"
                    >
                        Friends <span className="k-num text-xl text-subtle">{formatCount(count)}</span>
                    </h1>
                    <p className="mt-0 mb-6 max-w-prose text-sm text-muted">
                        People you follow who follow you back. Unfollow someone and they leave this list, nothing else
                        changes.
                    </p>

                    {friends.length === 0 ? (
                        <EmptyState title="No friends yet">
                            When someone you follow follows you back, they show up here. The suggestions are a good
                            place to start.
                        </EmptyState>
                    ) : (
                        <Card padded={false} className="overflow-hidden">
                            <ul className="m-0 list-none divide-y divide-line p-0" aria-label="Your friends">
                                {friends.map((person) => (
                                    <li key={person.id}>
                                        <PersonRow person={person} note={person.bio} />
                                    </li>
                                ))}
                            </ul>
                        </Card>
                    )}

                    {next ? (
                        <div className="mt-6 flex justify-center">
                            <Button
                                disabled={loading}
                                onClick={() =>
                                    router.reload({
                                        only: ['friends', 'next'],
                                        data: { before: next },
                                        onStart: () => setLoading(true),
                                        onFinish: () => setLoading(false),
                                    })
                                }
                            >
                                {loading ? 'Loading…' : 'Older'}
                            </Button>
                        </div>
                    ) : null}
                </section>

                <aside aria-labelledby="suggestions-heading" className="lg:pt-14">
                    <h2 id="suggestions-heading" className="mt-0 mb-3 text-base font-semibold tracking-tight">
                        People you might know
                    </h2>
                    <Deferred data="suggestions" fallback={<p className="text-sm text-muted">Looking around…</p>}>
                        <Suggestions suggestions={suggestions ?? []} />
                    </Deferred>
                </aside>
            </div>
        </SiteLayout>
    );
}

function Suggestions({ suggestions }: { suggestions: Suggestion[] }) {
    if (suggestions.length === 0) {
        return (
            <p className="m-0 text-sm text-muted">
                Follow a few fans or add series to your{' '}
                <Link href="/series" className="k-link">
                    watchlist
                </Link>{' '}
                and suggestions will follow.
            </p>
        );
    }

    return (
        <Card padded={false} className="overflow-hidden">
            <ul className="m-0 list-none divide-y divide-line p-0">
                {suggestions.map(({ person, reason }) => (
                    <li key={person.id}>
                        <PersonRow
                            person={person}
                            compact
                            note={
                                reason.kind === 'friends' ? (
                                    `Followed by ${reason.count} ${reason.count === 1 ? 'friend' : 'friends'}`
                                ) : (
                                    <>
                                        Also watching{' '}
                                        <Link href={`/series/${reason.slug}`} className="k-link">
                                            {reason.series}
                                        </Link>
                                        {reason.count > 1 ? ` and ${reason.count - 1} more` : ''}
                                    </>
                                )
                            }
                            action={
                                <button
                                    type="button"
                                    className={buttonClass('primary', '', 'sm')}
                                    onClick={() =>
                                        router.post(`/@${person.handle}/follow`, {}, { preserveScroll: true })
                                    }
                                    aria-label={`Follow ${person.name}`}
                                >
                                    <Icon name="plus" size={14} />
                                    Follow
                                </button>
                            }
                        />
                    </li>
                ))}
            </ul>
        </Card>
    );
}
