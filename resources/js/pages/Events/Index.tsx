import { Head, Link, router, usePage } from '@inertiajs/react';
import { Button, EmptyState, Icon, buttonClass } from '@koma/ui';
import { useState } from 'react';

import CommunityTabs from '@/components/CommunityTabs';
import EventTile from '@/components/EventTile';
import { isAmbiguous, readerZone, zoneCity } from '@/components/EventTime';
import SiteLayout from '@/layouts/SiteLayout';
import type { SharedProps } from '@/types';
import { EVENT_KINDS } from '@/types/community';
import type { EventCard, EventKind } from '@/types/community';

type Format = '' | 'online' | 'in_person';

const FORMATS: { value: Format; label: string }[] = [
    { value: '', label: 'Anywhere' },
    { value: 'online', label: 'Online' },
    { value: 'in_person', label: 'In person' },
];

/** C40: what's coming up, soonest first, or the events you answered. */
export default function Index({
    events,
    next,
    kind,
    format,
    mine,
}: {
    events: EventCard[];
    next: string | null;
    kind: EventKind | '';
    format: Format;
    mine: boolean;
}) {
    const signedIn = usePage<SharedProps>().props.auth.user !== null;
    const [loading, setLoading] = useState(false);
    const zone = readerZone();
    const href = (change: { kind?: EventKind | ''; format?: Format; mine?: boolean }) => {
        const params = new URLSearchParams();
        const chosen = { kind, format, mine, ...change };
        if (chosen.mine) {
            params.set('mine', '1');
        } else {
            if (chosen.kind) params.set('kind', chosen.kind);
            if (chosen.format) params.set('format', chosen.format);
        }
        const query = params.toString();

        return `/events${query ? `?${query}` : ''}`;
    };

    return (
        <SiteLayout>
            <Head title="Events" />
            <div className="k-page grid max-w-[1040px] grid-cols-1 gap-8 pt-8 sm:pt-12">
                <CommunityTabs />
                <header className="grid gap-4 md:grid-cols-[minmax(0,1fr)_auto] md:items-end">
                    <div>
                        <p className="k-eyebrow">Watch together</p>
                        <h1 className="mt-1 mb-2 text-[clamp(28px,4vw,40px)] leading-tight font-semibold tracking-[-0.03em]">
                            Events
                        </h1>
                        <p className="m-0 max-w-prose text-sm text-muted">
                            Screenings, meetups and cosplay days, online and in person.{' '}
                            {isAmbiguous(zone)
                                ? 'Times are shown in Japan and India time.'
                                : `Times are shown in your time (${zoneCity(zone)}).`}
                        </p>
                    </div>
                    <Link href={signedIn ? '/events/new' : '/login'} className={buttonClass('primary')}>
                        <Icon name="plus" size={16} />
                        Put up an event
                    </Link>
                </header>

                <section aria-labelledby="events-heading" className="grid gap-3">
                    <div className="flex flex-wrap items-center gap-3">
                        {signedIn ? (
                            <nav className="k-segmented" aria-label="Whose events">
                                <Link href={href({ mine: false })} aria-current={mine ? undefined : 'page'}>
                                    Everything
                                </Link>
                                <Link href={href({ mine: true })} aria-current={mine ? 'page' : undefined}>
                                    Yours
                                </Link>
                            </nav>
                        ) : null}
                        {mine ? null : (
                            <>
                                <nav className="k-segmented" aria-label="Kind of event">
                                    {[{ value: '' as const, plural: 'All' }, ...EVENT_KINDS].map((option) => (
                                        <Link
                                            key={option.value}
                                            href={href({ kind: option.value })}
                                            aria-current={kind === option.value ? 'page' : undefined}
                                        >
                                            {option.plural}
                                        </Link>
                                    ))}
                                </nav>
                                <nav className="k-segmented" aria-label="Where">
                                    {FORMATS.map((option) => (
                                        <Link
                                            key={option.value}
                                            href={href({ format: option.value })}
                                            aria-current={format === option.value ? 'page' : undefined}
                                        >
                                            {option.label}
                                        </Link>
                                    ))}
                                </nav>
                            </>
                        )}
                    </div>
                    <h2 id="events-heading" className="sr-only">
                        {mine ? 'Events you answered' : 'Coming up'}
                    </h2>
                    {events.length === 0 ? (
                        <EmptyState title={mine ? 'Nothing on your list' : 'Nothing coming up'}>
                            {mine
                                ? "Mark yourself going or interested on an event and it's kept here."
                                : kind || format
                                  ? 'Try another kind of event, or anywhere.'
                                  : 'Put one up: a watch party, a meetup or a cosplay day.'}
                        </EmptyState>
                    ) : (
                        <div className="grid gap-3 md:grid-cols-2">
                            {events.map((event) => (
                                <EventTile key={event.id} event={event} />
                            ))}
                        </div>
                    )}
                    {next ? (
                        <div className="mt-3 flex justify-center">
                            <Button
                                disabled={loading}
                                onClick={() =>
                                    router.reload({
                                        only: ['events', 'next'],
                                        data: {
                                            after: next,
                                            kind: kind || undefined,
                                            format: format || undefined,
                                            mine: mine ? '1' : undefined,
                                        },
                                        onStart: () => setLoading(true),
                                        onFinish: () => setLoading(false),
                                    })
                                }
                            >
                                {loading ? 'Loading…' : 'Later events'}
                            </Button>
                        </div>
                    ) : null}
                </section>
            </div>
        </SiteLayout>
    );
}
