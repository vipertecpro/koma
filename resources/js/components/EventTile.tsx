import { Link } from '@inertiajs/react';
import { Icon, formatCount } from '@koma/ui';

import EventTime, { calendarDay } from '@/components/EventTime';
import VerifiedBadge from '@/components/VerifiedBadge';
import { EVENT_KINDS } from '@/types/community';
import type { EventCard } from '@/types/community';

export function eventKindLabel(kind: EventCard['kind']): string {
    return EVENT_KINDS.find((option) => option.value === kind)?.label ?? kind;
}

/** Going and the room left, as one short phrase. */
export function goingLine(event: Pick<EventCard, 'going_count' | 'capacity' | 'full'>): string {
    const going = `${formatCount(event.going_count)} going`;
    if (event.capacity === null) {
        return going;
    }

    return event.full ? `${going} · full` : `${going} of ${formatCount(event.capacity)}`;
}

/** An event in a list: the date block, title, when and where, the host and who's going. */
export default function EventTile({ event }: { event: EventCard }) {
    const { day, month } = calendarDay(event.starts_at);

    return (
        <Link
            href={`/events/${event.id}`}
            className="k-card group grid grid-cols-[auto_minmax(0,1fr)] items-start gap-4 p-4 no-underline transition-colors hover:border-line-strong"
        >
            <span
                aria-hidden="true"
                className="grid w-12 justify-items-center rounded-md border border-line bg-surface-2 py-1.5 leading-none"
            >
                <span className="text-[11px] font-medium text-accent uppercase">{month}</span>
                <span className="k-num mt-1 text-xl font-semibold text-fg">{day}</span>
            </span>
            <span className="grid min-w-0 gap-1.5">
                <span className="flex flex-wrap items-center gap-1.5">
                    <span className="k-chip">{eventKindLabel(event.kind)}</span>
                    {event.rsvp === 'going' ? <span className="k-chip k-chip--accent">You're going</span> : null}
                    {event.rsvp === 'interested' ? <span className="k-chip">Interested</span> : null}
                    {event.cancelled ? <span className="k-chip k-chip--danger">Cancelled</span> : null}
                </span>
                <span className="line-clamp-2 font-semibold break-words text-fg group-hover:text-accent">
                    {event.title}
                </span>
                <EventTime startsAt={event.starts_at} endsAt={event.ends_at} timeZone={event.time_zone} compact />
                <span className="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1 text-xs text-subtle">
                    <span className="inline-flex items-center gap-1">
                        <Icon name={event.online ? 'globe' : 'mapPin'} size={13} />
                        {event.online ? 'Online' : event.city}
                    </span>
                    <span className="inline-flex min-w-0 items-center gap-1">
                        <span className="truncate">{event.host.name}</span>
                        {event.host.verified ? <VerifiedBadge size={12} /> : null}
                    </span>
                    <span className="k-num">{goingLine(event)}</span>
                </span>
            </span>
        </Link>
    );
}
