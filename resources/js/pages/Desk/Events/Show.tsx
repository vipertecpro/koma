import { Form, Head, Link, router } from '@inertiajs/react';
import { Button, Card, Icon, TextField, buttonClass } from '@koma/ui';

import { eventKindLabel, goingLine } from '@/components/EventTile';
import { formatRange } from '@/components/EventTime';
import PersonRow from '@/components/PersonRow';
import { PostText } from '@/components/Post';
import DeskLayout, { DeskEmpty } from '@/layouts/DeskLayout';
import type { PersonSummary } from '@/types';
import type { EventDetail } from '@/types/community';

interface Props {
    event: {
        detail: EventDetail;
        made_by: PersonSummary | null;
        suspension: { at: string; by: string | null; reason: string | null } | null;
    };
    going: PersonSummary[];
}

/** A18: one event for staff: everything, the private address and link included, even while suspended. */
export default function Show({ event, going }: Props) {
    const { detail, made_by, suspension } = event;
    const base = `/desk/events/${detail.id}`;

    return (
        <DeskLayout
            title={detail.title}
            back={{ href: '/desk/events', label: 'Events' }}
            actions={
                suspension ? null : (
                    <Link href={`/events/${detail.id}`} className={buttonClass('secondary', '', 'sm')}>
                        View the event
                        <Icon name="arrowRight" size={14} />
                    </Link>
                )
            }
        >
            <Head title={`${detail.title} · The Desk`} />
            <div className="grid gap-6 lg:grid-cols-[minmax(0,1fr)_340px]">
                <div className="grid min-w-0 content-start gap-6">
                    <Card>
                        <p className="m-0 font-mono text-xs text-subtle">
                            /events/{detail.id} · {detail.time_zone}
                        </p>
                        <div className="mt-2 flex flex-wrap gap-1.5">
                            <span className="k-chip">{eventKindLabel(detail.kind)}</span>
                            <span className="k-chip">{detail.online ? 'Online' : 'In person'}</span>
                            {detail.cancelled ? <span className="k-chip k-chip--warn">Cancelled</span> : null}
                            {detail.ended ? <span className="k-chip">Finished</span> : null}
                            {suspension ? <span className="k-chip k-chip--danger">Suspended</span> : null}
                            {detail.where_for_going ? <span className="k-chip">Place for people going</span> : null}
                        </div>
                        <dl className="mt-4 mb-0 grid gap-2 text-sm sm:grid-cols-[120px_minmax(0,1fr)]">
                            <dt className="text-subtle">When (UTC)</dt>
                            <dd className="m-0">{formatRange(detail.starts_at, detail.ends_at, 'UTC')}</dd>
                            <dt className="text-subtle">Host's clock</dt>
                            <dd className="m-0">{formatRange(detail.starts_at, detail.ends_at, detail.time_zone)}</dd>
                            <dt className="text-subtle">Host</dt>
                            <dd className="m-0">
                                {detail.host.name} ({detail.host.kind})
                            </dd>
                            {detail.online ? (
                                <>
                                    <dt className="text-subtle">Link</dt>
                                    <dd className="m-0 font-mono text-xs break-all">{detail.link ?? '—'}</dd>
                                </>
                            ) : (
                                <>
                                    <dt className="text-subtle">City</dt>
                                    <dd className="m-0">{detail.city}</dd>
                                    <dt className="text-subtle">Venue</dt>
                                    <dd className="m-0 break-words">{detail.venue ?? '—'}</dd>
                                    <dt className="text-subtle">Address</dt>
                                    <dd className="m-0 break-words">{detail.address ?? '—'}</dd>
                                </>
                            )}
                            <dt className="text-subtle">Answers</dt>
                            <dd className="m-0">
                                {goingLine(detail)} · {detail.interested_count} interested
                            </dd>
                        </dl>
                    </Card>

                    <Card title="Description">
                        {detail.description ? (
                            <PostText text={detail.description} className="text-sm break-words" />
                        ) : (
                            <p className="m-0 text-sm text-muted">No description.</p>
                        )}
                    </Card>
                </div>

                <div className="grid content-start gap-6">
                    <Card title="Made by" padded={false}>
                        {made_by ? (
                            <PersonRow person={made_by} compact />
                        ) : (
                            <DeskEmpty title="Account gone">The fan who made it has deleted their account.</DeskEmpty>
                        )}
                    </Card>

                    {suspension ? (
                        <Card title="Suspension">
                            <p className="mt-0 mb-1 text-sm text-muted">
                                Suspended {suspension.at}
                                {suspension.by ? ` by @${suspension.by}` : ''}.
                            </p>
                            {suspension.reason ? <p className="mt-0 mb-3 text-sm">{suspension.reason}</p> : null}
                            <Button
                                className="w-full"
                                onClick={() => router.delete(`${base}/suspension`, { preserveScroll: true })}
                            >
                                Lift the suspension
                            </Button>
                        </Card>
                    ) : (
                        <Card title="Suspend">
                            <p className="mt-0 mb-3 text-sm text-muted">
                                The event disappears for everyone but staff, its hosts included, and drops out of
                                reminders until it's lifted.
                            </p>
                            <Form
                                action={`${base}/suspension`}
                                method="post"
                                resetOnSuccess
                                className="grid gap-3"
                                options={{ preserveScroll: true }}
                            >
                                {({ errors, processing }) => (
                                    <>
                                        <TextField
                                            label="Reason (shown to staff)"
                                            name="reason"
                                            required
                                            maxLength={300}
                                            error={errors.reason}
                                        />
                                        <Button type="submit" variant="danger" disabled={processing} className="w-full">
                                            Suspend the event
                                        </Button>
                                    </>
                                )}
                            </Form>
                        </Card>
                    )}

                    <Card title="Going" padded={false}>
                        {going.length === 0 ? (
                            <DeskEmpty title="Nobody yet">Nobody has said they're going.</DeskEmpty>
                        ) : (
                            <ul className="m-0 list-none divide-y divide-line p-0">
                                {going.map((person) => (
                                    <li key={person.id}>
                                        <PersonRow person={person} compact />
                                    </li>
                                ))}
                            </ul>
                        )}
                    </Card>
                </div>
            </div>
        </DeskLayout>
    );
}
