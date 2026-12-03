import { Head, Link, router } from '@inertiajs/react';
import { Avatar, Button, Icon, TextField } from '@koma/ui';
import { useRef, useState } from 'react';
import type { FormEvent } from 'react';

import VerifiedBadge from '@/components/VerifiedBadge';
import AppLayout from '@/layouts/AppLayout';
import { newClientId, tooFast } from '@/messages';
import type { MessageLimits, MessagePerson } from '@/types/messages';

/**
 * Writing to someone new, or starting a group. People you follow are offered first; anyone else
 * can be named by handle, and a message to someone who doesn't follow you becomes a request.
 */
export default function New({
    mode,
    to,
    contacts,
    limits,
}: {
    mode: 'direct' | 'group';
    to: MessagePerson | null;
    contacts: MessagePerson[];
    limits: MessageLimits;
}) {
    const group = mode === 'group';

    return (
        <AppLayout>
            <Head title={group ? 'New group' : 'New message'} />
            <div className="k-page grid max-w-[640px] gap-5 pt-8">
                <div className="flex items-center justify-between gap-4">
                    <h1 className="m-0 text-2xl font-semibold tracking-[-0.02em]">
                        {group ? 'New group' : 'New message'}
                    </h1>
                    <Link href="/messages" className="text-sm text-muted no-underline hover:text-fg">
                        Cancel
                    </Link>
                </div>
                <nav className="k-tabs" aria-label="What to start">
                    <Link href="/messages/new" className="k-tab" aria-current={group ? undefined : 'page'}>
                        Message
                    </Link>
                    <Link href="/messages/new?group=1" className="k-tab" aria-current={group ? 'page' : undefined}>
                        Group
                    </Link>
                </nav>
                {group ? (
                    <GroupForm contacts={contacts} limits={limits} />
                ) : (
                    <DirectForm to={to} contacts={contacts} limits={limits} />
                )}
            </div>
        </AppLayout>
    );
}

function DirectForm({
    to,
    contacts,
    limits,
}: {
    to: MessagePerson | null;
    contacts: MessagePerson[];
    limits: MessageLimits;
}) {
    const [handle, setHandle] = useState(to ? `@${to.handle}` : '');
    const [body, setBody] = useState('');
    const [busy, setBusy] = useState(false);
    const [errors, setErrors] = useState<Record<string, string>>({});
    const length = Array.from(body).length; // Code points, as the server counts them.
    // The same id with every try of the same message, so a retry after a lost answer sends it once.
    const clientId = useRef(newClientId());

    const submit = (event: FormEvent) => {
        event.preventDefault();
        router.post(
            '/messages',
            { to: handle, body, client_id: clientId.current },
            {
                onStart: () => setBusy(true),
                onFinish: () => setBusy(false),
                onError: (bag) => setErrors(bag as Record<string, string>),
                onHttpException: tooFast((message) => setErrors({ form: message })),
            },
        );
    };

    return (
        <form className="k-card grid gap-5 p-4 sm:p-6" onSubmit={submit}>
            <TextField
                label="To"
                name="to"
                value={handle}
                onChange={(event) => setHandle(event.target.value)}
                placeholder="@handle"
                autoComplete="off"
                maxLength={32}
                required
                error={errors.to}
                hint="Someone who doesn't follow you gets a request. You can send three messages until they accept."
            />
            {contacts.length > 0 ? (
                <People
                    label="People you follow"
                    people={contacts}
                    picked={(person) => handle.replace(/^@/, '').toLowerCase() === person.handle}
                    onPick={(person) => setHandle(`@${person.handle}`)}
                />
            ) : null}
            <div className="grid gap-1.5">
                <label htmlFor="first-message" className="k-label">
                    Message
                </label>
                <textarea
                    id="first-message"
                    className="k-textarea"
                    rows={4}
                    dir="auto"
                    value={body}
                    onChange={(event) => {
                        setBody(event.target.value);
                        clientId.current = newClientId();
                    }}
                    aria-invalid={errors.body ? true : undefined}
                    aria-describedby="first-message-note"
                    required
                />
                <p id="first-message-note" className={`m-0 text-xs ${errors.body ? 'text-danger' : 'text-subtle'}`}>
                    {errors.body ?? `${length} / ${limits.body}`}
                </p>
            </div>
            {errors.form ? (
                <p className="m-0 text-sm text-danger" role="alert">
                    {errors.form}
                </p>
            ) : null}
            <Button
                type="submit"
                variant="primary"
                className="justify-self-end"
                disabled={busy || body.trim() === '' || length > limits.body}
            >
                Send
            </Button>
        </form>
    );
}

function GroupForm({ contacts, limits }: { contacts: MessagePerson[]; limits: MessageLimits }) {
    const [name, setName] = useState('');
    const [handles, setHandles] = useState<string[]>([]);
    const [extra, setExtra] = useState('');
    const [busy, setBusy] = useState(false);
    const [errors, setErrors] = useState<Record<string, string>>({});
    const room = limits.members - 1;

    const toggle = (handle: string) =>
        setHandles((held) => (held.includes(handle) ? held.filter((item) => item !== handle) : [...held, handle]));

    const addTyped = () => {
        const handle = extra.trim().replace(/^@/, '').toLowerCase();
        if (handle !== '' && !handles.includes(handle)) setHandles((held) => [...held, handle]);
        setExtra('');
    };

    const submit = (event: FormEvent) => {
        event.preventDefault();
        router.post(
            '/messages',
            { name, handles },
            {
                onStart: () => setBusy(true),
                onFinish: () => setBusy(false),
                onError: (bag) => setErrors(bag as Record<string, string>),
                onHttpException: tooFast((message) => setErrors({ form: message })),
            },
        );
    };

    const others = handles.filter((handle) => !contacts.some((person) => person.handle === handle));

    return (
        <form className="k-card grid gap-5 p-4 sm:p-6" onSubmit={submit}>
            <TextField
                label="Group name"
                name="name"
                value={name}
                onChange={(event) => setName(event.target.value)}
                maxLength={limits.name}
                dir="auto"
                required
                error={errors.name}
                hint="Everyone in the group sees the name. Admins can change it."
            />
            {contacts.length > 0 ? (
                <People
                    label={`Add people (${handles.length} of up to ${room})`}
                    people={contacts}
                    picked={(person) => handles.includes(person.handle)}
                    onPick={(person) => toggle(person.handle)}
                    multiple
                />
            ) : (
                <p className="m-0 text-sm text-muted">Follow some fans to add them in a tap, or add them by handle.</p>
            )}
            <div className="grid gap-1.5">
                <label htmlFor="extra-handle" className="k-label">
                    Add by handle
                </label>
                <div className="flex gap-2">
                    <input
                        id="extra-handle"
                        className="k-input"
                        value={extra}
                        placeholder="@handle"
                        maxLength={32}
                        autoComplete="off"
                        onChange={(event) => setExtra(event.target.value)}
                        onKeyDown={(event) => {
                            if (event.key === 'Enter') {
                                event.preventDefault();
                                addTyped();
                            }
                        }}
                    />
                    <Button type="button" onClick={addTyped} disabled={extra.trim() === ''}>
                        Add
                    </Button>
                </div>
                {others.length > 0 ? (
                    <ul className="m-0 flex list-none flex-wrap gap-1.5 p-0" aria-label="Added by handle">
                        {others.map((handle) => (
                            <li key={handle}>
                                <button type="button" className="k-chip" onClick={() => toggle(handle)}>
                                    @{handle}
                                    <Icon name="x" size={13} />
                                    <span className="sr-only">Remove</span>
                                </button>
                            </li>
                        ))}
                    </ul>
                ) : null}
                {errors.handles ? <p className="m-0 text-xs text-danger">{errors.handles}</p> : null}
                <p className="m-0 text-xs text-subtle">
                    People who follow you join straight away; anyone else gets an invitation to accept.
                </p>
            </div>
            {errors.form ? (
                <p className="m-0 text-sm text-danger" role="alert">
                    {errors.form}
                </p>
            ) : null}
            <Button
                type="submit"
                variant="primary"
                className="justify-self-end"
                disabled={busy || name.trim() === '' || handles.length === 0 || handles.length > room}
            >
                Start group
            </Button>
        </form>
    );
}

/** People to pick from, as a list of toggles. */
export function People({
    label,
    people,
    picked,
    onPick,
    multiple = false,
}: {
    label: string;
    people: MessagePerson[];
    picked: (person: MessagePerson) => boolean;
    onPick: (person: MessagePerson) => void;
    multiple?: boolean;
}) {
    return (
        <fieldset className="m-0 grid gap-2 border-0 p-0">
            <legend className="k-label mb-2">{label}</legend>
            <ul className="m-0 grid max-h-72 list-none gap-1 overflow-y-auto p-0">
                {people.map((person) => (
                    <li key={person.id}>
                        <button
                            type="button"
                            aria-pressed={picked(person)}
                            onClick={() => onPick(person)}
                            className="flex w-full items-center gap-3 rounded-md border-0 bg-transparent px-2 py-1.5 text-left text-fg hover:bg-surface-2 aria-pressed:bg-surface-2"
                        >
                            <Avatar src={person.avatar_url} name={person.name} size={32} />
                            <span className="min-w-0 flex-1">
                                <span className="flex items-center gap-1 truncate text-sm font-medium">
                                    {person.name}
                                    {person.verified ? <VerifiedBadge size={12} /> : null}
                                </span>
                                <span className="block truncate text-xs text-subtle">@{person.handle}</span>
                            </span>
                            {picked(person) ? (
                                <>
                                    <Icon name="check" size={16} />
                                    <span className="sr-only">{multiple ? 'Added' : 'Chosen'}</span>
                                </>
                            ) : null}
                        </button>
                    </li>
                ))}
            </ul>
        </fieldset>
    );
}
