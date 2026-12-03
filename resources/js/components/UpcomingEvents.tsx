import { Link } from '@inertiajs/react';
import { Icon, buttonClass } from '@koma/ui';

import EventTile from '@/components/EventTile';
import type { EventCard } from '@/types/community';

/** A club's or page's next few events, with a way to add one for the people who run it. */
export default function UpcomingEvents({
    events,
    host,
    canHost,
}: {
    events: EventCard[];
    /** `club:{slug}` or `page:{slug}`, for the new-event form. */
    host: string;
    canHost: boolean;
}) {
    if (events.length === 0 && !canHost) {
        return null;
    }

    return (
        <section aria-labelledby="events-heading" className="grid content-start gap-3">
            <div className="flex items-center justify-between gap-3">
                <h2 id="events-heading" className="m-0 text-base font-semibold tracking-tight">
                    Upcoming events
                </h2>
                {canHost ? (
                    <Link
                        href={`/events/new?${new URLSearchParams({ host })}`}
                        className={buttonClass('ghost', '', 'sm')}
                    >
                        <Icon name="plus" size={14} />
                        Put one up
                    </Link>
                ) : null}
            </div>
            {events.length === 0 ? (
                <p className="m-0 text-sm text-muted">Nothing planned yet.</p>
            ) : (
                <div className="grid gap-3">
                    {events.map((event) => (
                        <EventTile key={event.id} event={event} />
                    ))}
                </div>
            )}
        </section>
    );
}
