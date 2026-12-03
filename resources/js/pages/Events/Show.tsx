import { Head, Link, router, usePage } from '@inertiajs/react';
import { Button, Card, Icon, buttonClass, formatCount, pop, useChannel } from '@koma/ui';
import { useEffect, useState } from 'react';

import { eventKindLabel, goingLine } from '@/components/EventTile';
import EventTime from '@/components/EventTime';
import PersonRow from '@/components/PersonRow';
import { PostText } from '@/components/Post';
import VerifiedBadge from '@/components/VerifiedBadge';
import SiteLayout from '@/layouts/SiteLayout';
import type { PersonSummary, SharedProps } from '@/types';
import type { EventDetail, EventHost } from '@/types/community';

function hostHref(host: EventHost): string {
    return host.kind === 'club'
        ? `/clubs/${host.slug}`
        : host.kind === 'page'
          ? `/pages/${host.slug}`
          : `/@${host.slug}`;
}

/** The counts a `events.counts` signal carries (track D): ids and numbers only. */
interface LiveCounts {
    event_id: number;
    going_count: number;
    interested_count: number;
    full: boolean;
}

function isLiveCounts(data: unknown): data is LiveCounts {
    return typeof data === 'object' && data !== null && typeof (data as LiveCounts).event_id === 'number';
}

/** C40–C41: one event, your answer, and who's going for the people allowed to see. */
export default function Show({ event: loaded, going }: { event: EventDetail; going: PersonSummary[] }) {
    const me = usePage<SharedProps>().props.auth.user;
    const signedIn = me !== null;
    // Track D: an answer anywhere moves the counts on this page too, for the host and fans who
    // answered; everyone else sees them on the next load.
    const [counts, setCounts] = useState<Omit<LiveCounts, 'event_id'> | null>(null);
    useEffect(() => setCounts(null), [loaded]);
    useChannel(me ? `private-users.${me.id}` : null, {
        'events.counts': (data) => {
            if (isLiveCounts(data) && data.event_id === loaded.id) {
                setCounts({
                    going_count: data.going_count,
                    interested_count: data.interested_count,
                    full: data.full,
                });
            }
        },
    });
    const event: EventDetail = counts ? { ...loaded, ...counts } : loaded;
    const base = `/events/${event.id}`;
    const open = !event.cancelled && !event.ended;

    return (
        <SiteLayout>
            <Head title={event.title} />
            <div className="k-page grid max-w-[1040px] grid-cols-1 gap-8 pt-8 sm:pt-12">
                <header className="grid gap-4">
                    <div className="flex flex-wrap items-center gap-2 text-sm text-muted">
                        <Link href="/events" className="no-underline hover:text-fg">
                            Events
                        </Link>
                        <span aria-hidden="true">/</span>
                        <span className="k-chip">{eventKindLabel(event.kind)}</span>
                        <span className="k-chip">{event.online ? 'Online' : 'In person'}</span>
                        {event.cancelled ? <span className="k-chip k-chip--danger">Cancelled</span> : null}
                        {event.ended && !event.cancelled ? <span className="k-chip">Finished</span> : null}
                    </div>
                    <h1 className="m-0 text-[clamp(26px,4vw,40px)] leading-tight font-semibold tracking-[-0.03em] break-words">
                        {event.title}
                    </h1>
                    <p className="m-0 flex flex-wrap items-center gap-1.5 text-sm text-muted">
                        Hosted by
                        <Link href={hostHref(event.host)} className="k-link inline-flex items-center gap-1 font-medium">
                            {event.host.name}
                            {event.host.verified ? <VerifiedBadge size={14} /> : null}
                        </Link>
                        {event.host.kind === 'club' ? <span className="text-subtle">(club)</span> : null}
                        {event.host.kind === 'page' ? <span className="text-subtle">(page)</span> : null}
                    </p>
                </header>

                <div className="grid gap-6 lg:grid-cols-[minmax(0,1fr)_320px]">
                    <div className="grid min-w-0 content-start gap-6">
                        <Card>
                            <dl className="m-0 grid gap-4 text-sm">
                                <div className="grid grid-cols-[20px_minmax(0,1fr)] gap-3">
                                    <dt className="text-subtle">
                                        <Icon name="calendar" size={18} />
                                        <span className="sr-only">When</span>
                                    </dt>
                                    <dd className="m-0">
                                        <EventTime
                                            startsAt={event.starts_at}
                                            endsAt={event.ends_at}
                                            timeZone={event.time_zone}
                                        />
                                    </dd>
                                </div>
                                <div className="grid grid-cols-[20px_minmax(0,1fr)] gap-3">
                                    <dt className="text-subtle">
                                        <Icon name={event.online ? 'globe' : 'mapPin'} size={18} />
                                        <span className="sr-only">Where</span>
                                    </dt>
                                    <dd className="m-0 grid gap-0.5 break-words">
                                        <Place event={event} />
                                    </dd>
                                </div>
                                <div className="grid grid-cols-[20px_minmax(0,1fr)] gap-3">
                                    <dt className="text-subtle">
                                        <Icon name="users" size={18} />
                                        <span className="sr-only">Who's going</span>
                                    </dt>
                                    <dd className="m-0 text-muted">
                                        <span className="k-num text-fg">{goingLine(event)}</span> ·{' '}
                                        <span className="k-num">{formatCount(event.interested_count)}</span> interested
                                    </dd>
                                </div>
                            </dl>
                        </Card>

                        <section aria-labelledby="about-heading" className="grid gap-3">
                            <h2 id="about-heading" className="m-0 text-base font-semibold tracking-tight">
                                About
                            </h2>
                            {event.description ? (
                                <PostText text={event.description} className="max-w-prose break-words" />
                            ) : (
                                <p className="m-0 text-sm text-muted">The host didn't add a description.</p>
                            )}
                        </section>
                    </div>

                    <div className="grid content-start gap-6">
                        <Card title="Your answer">
                            {!signedIn ? (
                                <Link href="/login" className={buttonClass('primary', 'w-full')}>
                                    Log in to answer
                                </Link>
                            ) : open ? (
                                <Answer event={event} base={base} />
                            ) : (
                                <p className="m-0 text-sm text-muted">
                                    {event.cancelled ? 'The host cancelled this event.' : 'This event has finished.'}
                                </p>
                            )}
                        </Card>

                        {event.can_manage ? (
                            <Card title="Hosting">
                                <div className="grid gap-2">
                                    {open ? (
                                        <>
                                            <Link href={`${base}/edit`} className={buttonClass('secondary', 'w-full')}>
                                                <Icon name="edit" size={16} />
                                                Edit the event
                                            </Link>
                                            <CancelEvent base={base} />
                                        </>
                                    ) : (
                                        <p className="m-0 text-sm text-muted">
                                            A cancelled or finished event can't be changed.
                                        </p>
                                    )}
                                </div>
                            </Card>
                        ) : null}

                        {event.can_see_going ? (
                            <Card title="Going" padded={false}>
                                {going.length === 0 ? (
                                    <p className="m-0 px-4 py-3 text-sm text-muted sm:px-5">Nobody yet.</p>
                                ) : (
                                    <ul className="m-0 list-none divide-y divide-line p-0">
                                        {going.map((person) => (
                                            <li key={person.id}>
                                                <PersonRow person={person} compact />
                                            </li>
                                        ))}
                                    </ul>
                                )}
                                {event.going_count > going.length ? (
                                    <p className="m-0 border-t border-line px-4 py-3 text-xs text-subtle sm:px-5">
                                        And {formatCount(event.going_count - going.length)} more.
                                    </p>
                                ) : null}
                            </Card>
                        ) : null}
                    </div>
                </div>
            </div>
        </SiteLayout>
    );
}

/** The city, venue, address or link, or what's kept back and why. */
function Place({ event }: { event: EventDetail }) {
    if (event.online) {
        if (event.link) {
            return (
                <a
                    href={event.link}
                    rel="nofollow ugc noopener noreferrer"
                    target="_blank"
                    className="k-link inline-flex max-w-full items-center gap-1"
                >
                    <span className="truncate">{event.link}</span>
                    <Icon name="external" size={14} />
                </a>
            );
        }
        return (
            <span className="text-muted">
                Online.{' '}
                {event.place_hidden ? 'The link is shared with people going.' : "The host hasn't added a link yet."}
            </span>
        );
    }

    return (
        <>
            <span className="font-medium text-fg">{event.city}</span>
            {event.venue ? <span>{event.venue}</span> : null}
            {event.address ? <span className="text-muted">{event.address}</span> : null}
            {event.place_hidden ? (
                <span className="text-muted">The venue and address are shared with people going.</span>
            ) : null}
        </>
    );
}

/** Going or interested, a reminder switch, and taking it back. */
function Answer({ event, base }: { event: EventDetail; base: string }) {
    const [busy, setBusy] = useState(false);
    const remind = event.remind ?? true;
    const send = (status: 'going' | 'interested', remindMe = remind) =>
        router.put(
            `${base}/rsvp`,
            { status, remind: remindMe },
            { preserveScroll: true, onStart: () => setBusy(true), onFinish: () => setBusy(false) },
        );
    const fullForMe = event.full && event.rsvp !== 'going';

    return (
        <div className="grid gap-3">
            <div className="grid grid-cols-2 gap-2">
                <Button
                    variant={event.rsvp === 'going' ? 'primary' : 'secondary'}
                    aria-pressed={event.rsvp === 'going'}
                    disabled={busy || fullForMe}
                    onClick={(click) => {
                        pop(click.currentTarget);
                        send('going');
                    }}
                >
                    {event.rsvp === 'going' ? <Icon name="check" size={16} /> : null}
                    Going
                </Button>
                <Button
                    variant={event.rsvp === 'interested' ? 'primary' : 'secondary'}
                    aria-pressed={event.rsvp === 'interested'}
                    disabled={busy}
                    onClick={() => send('interested')}
                >
                    {event.rsvp === 'interested' ? <Icon name="check" size={16} /> : null}
                    Interested
                </Button>
            </div>
            {fullForMe ? (
                <p className="m-0 text-sm text-muted">It's full. Mark yourself interested and keep an eye on it.</p>
            ) : null}
            {event.rsvp ? (
                <>
                    <label className="flex items-start gap-2 text-sm">
                        <input
                            type="checkbox"
                            className="k-check mt-0.5"
                            checked={remind}
                            disabled={busy}
                            onChange={(change) => send(event.rsvp ?? 'interested', change.target.checked)}
                        />
                        <span>
                            Remind me a day and an hour before
                            <span className="block text-xs text-subtle">
                                In your notifications here, and through the Koma app on your phone.
                            </span>
                        </span>
                    </label>
                    <Button
                        variant="ghost"
                        disabled={busy}
                        onClick={() => router.delete(`${base}/rsvp`, { preserveScroll: true })}
                    >
                        Take my answer back
                    </Button>
                </>
            ) : null}
        </div>
    );
}

function CancelEvent({ base }: { base: string }) {
    const [asking, setAsking] = useState(false);

    if (!asking) {
        return (
            <Button variant="ghost" onClick={() => setAsking(true)}>
                Cancel the event
            </Button>
        );
    }

    return (
        <div className="grid gap-2 rounded-md border border-line p-3">
            <p className="m-0 text-sm">
                Cancel it for everyone? It stays up marked as cancelled, and can't be brought back.
            </p>
            <div className="flex gap-2">
                <Button
                    variant="danger"
                    size="sm"
                    onClick={() => router.post(`${base}/cancellation`, {}, { preserveScroll: true })}
                >
                    Cancel the event
                </Button>
                <Button size="sm" onClick={() => setAsking(false)}>
                    Keep it
                </Button>
            </div>
        </div>
    );
}
