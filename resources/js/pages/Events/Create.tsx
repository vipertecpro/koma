import { Form, Head, Link } from '@inertiajs/react';
import { Button, SelectField, TextArea, TextField } from '@koma/ui';
import { useMemo, useState } from 'react';

import { isAmbiguous, readerZone } from '@/components/EventTime';
import AppLayout from '@/layouts/AppLayout';
import { EVENT_KINDS } from '@/types/community';
import type { EventDetail, EventKind, HostChoice } from '@/types/community';

/** C40: putting up an event as yourself, or as a club you moderate or a page you manage. */
export default function Create({ hosts, host }: { hosts: HostChoice[]; host: string }) {
    return (
        <AppLayout>
            <Head title="Put up an event" />
            <div className="k-page grid max-w-[720px] gap-6 pt-8 sm:pt-12">
                <div className="flex items-center justify-between gap-4">
                    <h1 className="m-0 text-2xl font-semibold tracking-[-0.02em]">Put up an event</h1>
                    <Link href="/events" className="text-sm text-muted no-underline hover:text-fg">
                        Cancel
                    </Link>
                </div>
                <EventForm action="/events" method="post" hosts={hosts} host={host} submit="Put it up" />
            </div>
        </AppLayout>
    );
}

type Errors = Record<string, string | undefined>;

/** The browser's own list of zones, with the reader's and the host's always in it. */
function zones(...always: string[]): string[] {
    let all: string[] = [];
    try {
        all = Intl.supportedValuesOf('timeZone');
    } catch {
        all = ['Asia/Tokyo', 'Asia/Kolkata', 'Europe/London', 'America/New_York', 'America/Los_Angeles'];
    }
    return [...new Set([...always.filter(Boolean), ...all])].sort();
}

/** The fields shared by making and editing an event. Times are the host's wall clock in the zone picked. */
export function EventForm({
    action,
    method,
    hosts = [],
    host = '',
    event,
    submit,
}: {
    action: string;
    method: 'post' | 'put';
    hosts?: HostChoice[];
    host?: string;
    event?: EventDetail;
    submit: string;
}) {
    const [online, setOnline] = useState(event ? event.online : true);
    const mine = readerZone();
    const defaultZone = event?.time_zone ?? (isAmbiguous(mine) ? 'Asia/Tokyo' : mine);
    const zoneList = useMemo(() => zones(defaultZone), [defaultZone]);

    return (
        <Form
            action={action}
            method={method}
            className="k-card grid gap-5 p-4 sm:p-6"
            transform={(data) => ({
                ...data,
                where_for_going: data.where_for_going === '1',
                capacity: data.capacity ? Number(data.capacity) : null,
            })}
        >
            {({ errors, processing }: { errors: Errors; processing: boolean }) => (
                <>
                    {!event && hosts.length > 0 ? (
                        <SelectField
                            label="Host it as"
                            name="host"
                            defaultValue={hosts.some((choice) => choice.value === host) ? host : ''}
                            hint="Fans see the club or page as the host, not you."
                            error={errors.host}
                        >
                            <option value="">Yourself</option>
                            {hosts.map((choice) => (
                                <option key={choice.value} value={choice.value}>
                                    {choice.value.startsWith('club:') ? 'Club' : 'Page'}: {choice.name}
                                </option>
                            ))}
                        </SelectField>
                    ) : null}
                    <TextField
                        label="Title"
                        name="title"
                        required
                        maxLength={100}
                        defaultValue={event?.title}
                        placeholder="Finale watch party"
                        error={errors.title}
                    />
                    <fieldset className="m-0 grid gap-2 border-0 p-0">
                        <legend className="k-label mb-1.5">What kind of event</legend>
                        <div className="flex flex-wrap gap-2">
                            {EVENT_KINDS.map((option) => (
                                <label
                                    key={option.value}
                                    className="k-card flex cursor-pointer items-center gap-2 px-3 py-2 text-sm has-[:checked]:border-accent"
                                >
                                    <input
                                        type="radio"
                                        name="kind"
                                        value={option.value}
                                        defaultChecked={option.value === (event?.kind ?? ('screening' as EventKind))}
                                        className="k-check"
                                    />
                                    {option.label}
                                </label>
                            ))}
                        </div>
                        {errors.kind ? (
                            <span className="k-error" role="alert">
                                {errors.kind}
                            </span>
                        ) : null}
                    </fieldset>
                    <fieldset className="m-0 grid gap-2 border-0 p-0">
                        <legend className="k-label mb-1.5">Where</legend>
                        <div className="flex flex-wrap gap-2">
                            {[
                                { value: 'online', label: 'Online', on: true },
                                { value: 'in_person', label: 'In person', on: false },
                            ].map((option) => (
                                <label
                                    key={option.value}
                                    className="k-card flex cursor-pointer items-center gap-2 px-3 py-2 text-sm has-[:checked]:border-accent"
                                >
                                    <input
                                        type="radio"
                                        name="format"
                                        value={option.value}
                                        checked={online === option.on}
                                        onChange={() => setOnline(option.on)}
                                        className="k-check"
                                    />
                                    {option.label}
                                </label>
                            ))}
                        </div>
                    </fieldset>
                    <div className="grid gap-4 sm:grid-cols-2">
                        <TextField
                            label="Starts"
                            name="starts"
                            type="datetime-local"
                            required
                            defaultValue={event?.starts_local}
                            error={errors.starts}
                        />
                        <TextField
                            label="Ends"
                            name="ends"
                            type="datetime-local"
                            required
                            defaultValue={event?.ends_local}
                            error={errors.ends}
                        />
                    </div>
                    <SelectField
                        label="Time zone"
                        name="time_zone"
                        defaultValue={defaultZone}
                        hint="The zone the times above are in. Everyone else sees them in their own time."
                        error={errors.time_zone}
                    >
                        {zoneList.map((zone) => (
                            <option key={zone} value={zone}>
                                {zone.replace(/_/g, ' ')}
                            </option>
                        ))}
                    </SelectField>
                    {online ? (
                        <TextField
                            label="Link (optional)"
                            name="link"
                            type="url"
                            maxLength={300}
                            defaultValue={event?.link ?? ''}
                            placeholder="https://"
                            hint="Where people join: a stream, a call or a room. You can add it later."
                            error={errors.link}
                        />
                    ) : (
                        <>
                            <TextField
                                label="City"
                                name="city"
                                required
                                maxLength={80}
                                defaultValue={event?.city ?? ''}
                                hint="Shown to everyone."
                                error={errors.city}
                            />
                            <TextField
                                label="Venue (optional)"
                                name="venue"
                                maxLength={120}
                                defaultValue={event?.venue ?? ''}
                                placeholder="Lantern Café, upstairs room"
                                error={errors.venue}
                            />
                            <TextField
                                label="Address (optional)"
                                name="address"
                                maxLength={300}
                                defaultValue={event?.address ?? ''}
                                error={errors.address}
                            />
                        </>
                    )}
                    <label className="flex items-start gap-2 text-sm">
                        <input
                            type="checkbox"
                            name="where_for_going"
                            value="1"
                            defaultChecked={event?.where_for_going ?? false}
                            className="k-check mt-0.5"
                        />
                        <span>
                            Only show {online ? 'the link' : 'the venue and address'} to people going
                            <span className="block text-xs text-subtle">
                                {online
                                    ? 'Everyone else sees that the event is online.'
                                    : 'Everyone else sees the city only.'}
                            </span>
                        </span>
                    </label>
                    <TextField
                        label="How many people can go (optional)"
                        name="capacity"
                        type="number"
                        inputMode="numeric"
                        min={1}
                        max={100000}
                        defaultValue={event?.capacity ?? ''}
                        hint="Once it's full, others can still mark themselves interested."
                        error={errors.capacity}
                        className="sm:max-w-48"
                    />
                    <TextArea
                        label="Description (optional)"
                        name="description"
                        rows={5}
                        maxLength={2000}
                        defaultValue={event?.description}
                        hint="What's on, what to bring, any spoilers to expect."
                        error={errors.description}
                    />
                    <Button type="submit" variant="primary" disabled={processing} className="justify-self-start">
                        {submit}
                    </Button>
                </>
            )}
        </Form>
    );
}
