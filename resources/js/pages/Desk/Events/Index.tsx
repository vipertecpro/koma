import { Form, Head, Link } from '@inertiajs/react';
import { Button, Card, Icon, buttonClass } from '@koma/ui';

import { eventKindLabel } from '@/components/EventTile';
import DeskLayout, { DeskEmpty, DeskTableFooter } from '@/layouts/DeskLayout';
import type { EventKind } from '@/types/community';

interface Row {
    id: number;
    title: string;
    kind: EventKind;
    online: boolean;
    city: string | null;
    starts: string;
    host: string;
    made_by: string;
    going_count: number;
    cancelled: boolean;
    suspended: boolean;
}

type State = '' | 'upcoming' | 'past' | 'cancelled' | 'suspended';

const tabs: { state: State; label: string }[] = [
    { state: '', label: 'All' },
    { state: 'upcoming', label: 'Upcoming' },
    { state: 'past', label: 'Past' },
    { state: 'cancelled', label: 'Cancelled' },
    { state: 'suspended', label: 'Suspended' },
];

const empty: Record<State, string> = {
    '': 'No events',
    upcoming: 'Nothing coming up',
    past: 'Nothing has happened yet',
    cancelled: 'Nothing cancelled',
    suspended: 'Nothing suspended',
};

/** A18: every event, newest first, for staff to check and suspend. */
export default function Index({
    events,
    next,
    filters,
}: {
    events: Row[];
    next: number | null;
    filters: { q: string; state: State };
}) {
    const tab = (state: State) =>
        `/desk/events?${new URLSearchParams({ ...(state ? { state } : {}), ...(filters.q ? { q: filters.q } : {}) })}`;
    const nextUrl = () =>
        `/desk/events?${new URLSearchParams({ q: filters.q, state: filters.state, before: String(next) })}`;

    return (
        <DeskLayout
            title="Events"
            description="Screenings, meetups and cosplay days fans put up. Suspend the ones that break the rules."
        >
            <Head title="Events · The Desk" />
            <div className="mb-4 flex flex-wrap items-center gap-3">
                <nav className="k-tabs" aria-label="Which events">
                    {tabs.map((option) => (
                        <Link
                            key={option.state}
                            href={tab(option.state)}
                            className="k-tab"
                            aria-current={filters.state === option.state ? 'page' : undefined}
                        >
                            {option.label}
                        </Link>
                    ))}
                </nav>
                <Form action="/desk/events" method="get" className="ml-auto flex w-full gap-2 sm:w-auto">
                    {filters.state ? <input type="hidden" name="state" value={filters.state} /> : null}
                    <label className="sr-only" htmlFor="q">
                        Event title
                    </label>
                    <input
                        id="q"
                        name="q"
                        defaultValue={filters.q}
                        placeholder="Title"
                        className="k-input k-input--search h-9 text-sm sm:w-56"
                        type="search"
                    />
                    <Button type="submit" size="sm">
                        Search
                    </Button>
                </Form>
            </div>

            <Card padded={false} className="overflow-hidden">
                <div className="overflow-x-auto">
                    <table className="k-table min-w-[760px] [&_td]:py-2.5">
                        <thead>
                            <tr>
                                <th>Event</th>
                                <th>Host</th>
                                <th>Starts</th>
                                <th>State</th>
                                <th className="text-right">Going</th>
                            </tr>
                        </thead>
                        <tbody>
                            {events.map((event) => (
                                <tr key={event.id}>
                                    <td>
                                        <Link
                                            href={`/desk/events/${event.id}`}
                                            className="group grid rounded-xs no-underline"
                                        >
                                            <span className="font-medium break-words text-fg group-hover:text-accent">
                                                {event.title}
                                            </span>
                                            <span className="font-mono text-xs text-subtle">
                                                #{event.id} · {event.online ? 'online' : event.city}
                                            </span>
                                        </Link>
                                    </td>
                                    <td className="text-muted">
                                        <span className="grid">
                                            <span>{event.host}</span>
                                            <span className="text-xs text-subtle">by @{event.made_by}</span>
                                        </span>
                                    </td>
                                    <td className="whitespace-nowrap text-muted">{event.starts}</td>
                                    <td>
                                        <span className="flex flex-wrap gap-1.5">
                                            <span className="k-chip">{eventKindLabel(event.kind)}</span>
                                            {event.cancelled ? (
                                                <span className="k-chip k-chip--warn">Cancelled</span>
                                            ) : null}
                                            {event.suspended ? (
                                                <span className="k-chip k-chip--danger">Suspended</span>
                                            ) : null}
                                        </span>
                                    </td>
                                    <td className="k-num">{event.going_count}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
                {events.length === 0 ? (
                    <DeskEmpty title={empty[filters.state]}>
                        {filters.q ? 'Try a shorter search.' : 'Events show up here as fans put them up.'}
                    </DeskEmpty>
                ) : (
                    <DeskTableFooter
                        action={
                            next ? (
                                <Link href={nextUrl()} className={buttonClass('secondary', '', 'sm')}>
                                    Older
                                    <Icon name="chevronRight" size={14} />
                                </Link>
                            ) : null
                        }
                    >
                        <span className="k-num">{events.length}</span> {events.length === 1 ? 'event' : 'events'} shown
                    </DeskTableFooter>
                )}
            </Card>
        </DeskLayout>
    );
}
