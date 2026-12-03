import { Head, Link, router } from '@inertiajs/react';
import { Avatar, Button, Card, Icon, TextField } from '@koma/ui';
import { useState } from 'react';
import type { FormEvent } from 'react';

import VerifiedBadge from '@/components/VerifiedBadge';
import AppLayout from '@/layouts/AppLayout';
import { timerLabel, tooFast } from '@/messages';
import { People } from '@/pages/Messages/New';
import { Receipts } from '@/pages/Messages/Index';
import type { MemberCard, MessageLimits, MessagePerson } from '@/types/messages';

interface SettingsView {
    id: number;
    kind: 'direct' | 'group';
    name: string | null;
    title: string;
    role: 'admin' | 'member';
    status: 'active' | 'request';
    members: MemberCard[];
    members_count: number;
    disappear_after: number | null;
    read_receipts: boolean;
}

const TIMERS = [
    { value: 'off', seconds: null },
    { value: 'day', seconds: 86_400 },
    { value: 'week', seconds: 604_800 },
] as const;

/**
 * A conversation's settings. In a group, admins rename it, set its timer and manage members;
 * anyone can leave. In a one-to-one conversation either person sets the timer.
 */
export default function Settings({
    conversation,
    contacts,
    limits,
}: {
    conversation: SettingsView;
    contacts: MessagePerson[];
    limits: MessageLimits;
}) {
    const group = conversation.kind === 'group';
    const admin = conversation.role === 'admin' && conversation.status === 'active';
    // In a one-to-one conversation a timer waits until both people are in it.
    const waiting = !group && conversation.members.some((member) => !member.is_me && member.status === 'request');
    const mayChangeTimer = conversation.status === 'active' && (group ? admin : !waiting);
    const timerNote = group
        ? "Only the group's admins can change this."
        : conversation.status !== 'active'
          ? 'Accept the request to set a timer.'
          : 'You can set a timer once they accept your request.';
    const me = conversation.members.find((member) => member.is_me);
    const back = `/messages/${conversation.id}`;
    // Why the last change didn't happen: asked to slow down, or refused.
    const [notice, setNotice] = useState<string | null>(null);

    return (
        <AppLayout>
            <Head title={`Settings · ${conversation.title}`} />
            <div className="k-page grid max-w-[640px] gap-5 pt-6">
                <Link
                    href={back}
                    className="inline-flex items-center gap-1.5 justify-self-start text-sm text-muted no-underline hover:text-fg"
                >
                    <Icon name="chevronLeft" size={15} />
                    Back to the conversation
                </Link>
                <h1 className="m-0 truncate text-2xl font-semibold tracking-[-0.02em]" dir="auto">
                    {conversation.title}
                </h1>
                {notice ? (
                    <p className="m-0 text-sm text-danger" role="alert">
                        {notice}
                    </p>
                ) : null}

                {group && admin ? (
                    <NameForm id={conversation.id} name={conversation.name ?? ''} limits={limits} />
                ) : null}

                <Card title="Disappearing messages">
                    <p className="mt-0 mb-3 text-sm text-muted">
                        New messages disappear for everyone this long after they're sent. Messages already sent keep the
                        timer they had.
                    </p>
                    <div className="flex flex-wrap gap-2" role="group" aria-label="Disappear after">
                        {TIMERS.map((timer) => (
                            <button
                                key={timer.value}
                                type="button"
                                className="k-chip"
                                aria-pressed={conversation.disappear_after === timer.seconds}
                                disabled={!mayChangeTimer}
                                onClick={() =>
                                    router.put(
                                        `/messages/${conversation.id}/settings`,
                                        { disappearing: timer.value },
                                        {
                                            preserveScroll: true,
                                            onSuccess: () => setNotice(null),
                                            onError: (bag) =>
                                                setNotice((bag as Record<string, string>).disappearing ?? null),
                                            onHttpException: tooFast(setNotice),
                                        },
                                    )
                                }
                            >
                                {timerLabel(timer.seconds)}
                            </button>
                        ))}
                    </div>
                    {!mayChangeTimer ? <p className="mt-3 mb-0 text-xs text-subtle">{timerNote}</p> : null}
                </Card>

                <Card title={group ? `Members · ${conversation.members_count}` : 'In this conversation'} padded={false}>
                    <ul className="m-0 list-none p-0">
                        {conversation.members.map((member) => (
                            <MemberRow
                                key={member.person.id}
                                id={conversation.id}
                                member={member}
                                manage={group && admin && !member.is_me}
                                onTooFast={setNotice}
                            />
                        ))}
                    </ul>
                </Card>

                {group && admin ? (
                    <AddMembers
                        id={conversation.id}
                        contacts={contacts.filter(
                            (person) => !conversation.members.some((member) => member.person.id === person.id),
                        )}
                        room={limits.members - conversation.members_count}
                    />
                ) : null}

                <Receipts on={conversation.read_receipts} />

                {group && me ? (
                    <div className="grid justify-items-start gap-2 border-t border-line pt-5">
                        <Button
                            variant="danger"
                            onClick={() => {
                                if (window.confirm('Leave this group? You will stop seeing its messages.')) {
                                    router.delete(`/messages/${conversation.id}/members/${me.person.handle}`, {
                                        onHttpException: tooFast(setNotice),
                                    });
                                }
                            }}
                        >
                            Leave group
                        </Button>
                        <p className="m-0 text-xs text-subtle">
                            If you're the last admin, the member who joined first becomes one.
                        </p>
                    </div>
                ) : null}
            </div>
        </AppLayout>
    );
}

function NameForm({ id, name, limits }: { id: number; name: string; limits: MessageLimits }) {
    const [value, setValue] = useState(name);
    const [error, setError] = useState<string | undefined>();
    const [busy, setBusy] = useState(false);

    const submit = (event: FormEvent) => {
        event.preventDefault();
        router.put(
            `/messages/${id}/settings`,
            { name: value },
            {
                preserveScroll: true,
                onStart: () => setBusy(true),
                onFinish: () => setBusy(false),
                onError: (bag) => setError((bag as Record<string, string>).name),
                onSuccess: () => setError(undefined),
                onHttpException: tooFast(setError),
            },
        );
    };

    return (
        <Card title="Name">
            <form className="grid gap-3" onSubmit={submit}>
                <TextField
                    label="Group name"
                    value={value}
                    onChange={(event) => setValue(event.target.value)}
                    maxLength={limits.name}
                    dir="auto"
                    required
                    error={error}
                />
                <Button
                    type="submit"
                    className="justify-self-end"
                    disabled={busy || value.trim() === '' || value === name}
                >
                    Save name
                </Button>
            </form>
        </Card>
    );
}

function MemberRow({
    id,
    member,
    manage,
    onTooFast,
}: {
    id: number;
    member: MemberCard;
    manage: boolean;
    onTooFast: (message: string) => void;
}) {
    const { person } = member;
    const base = `/messages/${id}/members/${person.handle}`;

    return (
        <li className="flex flex-wrap items-center gap-3 border-t border-line px-4 py-3 first:border-t-0">
            <Avatar src={person.avatar_url} name={person.name} size={36} />
            <Link href={`/@${person.handle}`} className="min-w-0 flex-1 text-fg no-underline">
                <span className="flex items-center gap-1 truncate text-sm font-medium">
                    {person.name}
                    {person.verified ? <VerifiedBadge size={12} /> : null}
                    {member.is_me ? <span className="font-normal text-subtle">(you)</span> : null}
                </span>
                <span className="block truncate text-xs text-subtle">@{person.handle}</span>
            </Link>
            {member.role === 'admin' ? <span className="k-chip k-chip--accent">Admin</span> : null}
            {member.status === 'request' ? <span className="k-chip">Invited</span> : null}
            {manage ? (
                // On a phone the actions take their own line, so the name isn't cut short.
                <span className="flex w-full justify-end gap-1.5 sm:w-auto">
                    {member.status === 'active' ? (
                        <Button
                            size="sm"
                            variant="ghost"
                            onClick={() =>
                                router.put(
                                    base,
                                    { role: member.role === 'admin' ? 'member' : 'admin' },
                                    { preserveScroll: true, onHttpException: tooFast(onTooFast) },
                                )
                            }
                        >
                            {member.role === 'admin' ? 'Remove admin' : 'Make admin'}
                        </Button>
                    ) : null}
                    <Button
                        size="sm"
                        variant="ghost"
                        onClick={() => {
                            if (window.confirm(`Remove ${person.name} from the group?`)) {
                                router.delete(base, { preserveScroll: true, onHttpException: tooFast(onTooFast) });
                            }
                        }}
                    >
                        Remove
                    </Button>
                </span>
            ) : null}
        </li>
    );
}

function AddMembers({ id, contacts, room }: { id: number; contacts: MessagePerson[]; room: number }) {
    const [handles, setHandles] = useState<string[]>([]);
    const [error, setError] = useState<string | undefined>();
    const [busy, setBusy] = useState(false);

    if (room <= 0) {
        return <p className="m-0 text-sm text-muted">This group is full.</p>;
    }

    return (
        <Card title="Add people">
            {contacts.length === 0 ? (
                <p className="m-0 text-sm text-muted">Everyone you follow is already here.</p>
            ) : (
                <div className="grid gap-3">
                    <People
                        label={`People you follow (${handles.length} of ${room} places)`}
                        people={contacts}
                        picked={(person) => handles.includes(person.handle)}
                        onPick={(person) =>
                            setHandles((held) =>
                                held.includes(person.handle)
                                    ? held.filter((handle) => handle !== person.handle)
                                    : [...held, person.handle],
                            )
                        }
                        multiple
                    />
                    {error ? <p className="m-0 text-xs text-danger">{error}</p> : null}
                    <Button
                        className="justify-self-end"
                        disabled={busy || handles.length === 0 || handles.length > room}
                        onClick={() =>
                            router.post(
                                `/messages/${id}/members`,
                                { handles },
                                {
                                    preserveScroll: true,
                                    onStart: () => setBusy(true),
                                    onFinish: () => setBusy(false),
                                    onSuccess: () => {
                                        setHandles([]);
                                        setError(undefined);
                                    },
                                    onError: (bag) => setError((bag as Record<string, string>).handles),
                                    onHttpException: tooFast(setError),
                                },
                            )
                        }
                    >
                        Add to group
                    </Button>
                </div>
            )}
        </Card>
    );
}
