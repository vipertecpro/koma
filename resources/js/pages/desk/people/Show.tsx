import { Form, Head, Link, router } from '@inertiajs/react';
import { Avatar, Button, Panel, TextField } from '@koma/ui';

import VerifiedBadge from '@/components/VerifiedBadge';
import DeskLayout from '@/layouts/DeskLayout';

interface Person {
    id: number;
    name: string;
    handle: string;
    email: string;
    bio: string | null;
    avatar_url: string | null;
    standing: 'active' | 'suspended' | 'banned';
    verified: boolean;
    email_verified: boolean;
    two_factor: boolean;
    suspended_until: string | null;
    moderation_note: string | null;
    followers_count: number;
    following_count: number;
    joined: string;
    last_seen: string | null;
}

interface Entry {
    id: number;
    action: string;
    details: Record<string, unknown>;
    actor: string | null;
    at: string;
}

interface Props {
    person: Person;
    roles: { id: number; name: string }[];
    history: Entry[];
    sessions: number;
    devices: number;
    permissions: string[];
}

export default function Show({ person, roles, history, sessions, devices, permissions }: Props) {
    const can = (permission: string) => permissions.includes(permission);
    const base = `/desk/people/${person.id}`;
    const act = (method: 'post' | 'delete', path: string) =>
        router.visit(`${base}${path}`, { method, preserveScroll: true });

    return (
        <DeskLayout
            title={person.name}
            actions={
                <Link href={`/@${person.handle}`} className="text-sm">
                    View public profile →
                </Link>
            }
        >
            <Head title={`${person.name} · The Desk`} />
            <div className="grid gap-5 lg:grid-cols-[1fr_360px]">
                <div className="grid content-start gap-5">
                    <Panel className="flex gap-4 p-4">
                        <Avatar src={person.avatar_url} name={person.name} size={64} />
                        <div className="min-w-0 text-sm">
                            <p className="flex items-center gap-1 text-lg font-bold">
                                {person.name} {person.verified ? <VerifiedBadge /> : null}
                            </p>
                            <p className="font-dot text-pencil">
                                @{person.handle} · #{person.id}
                            </p>
                            <p>
                                {person.email} {person.email_verified ? '(confirmed)' : '(not confirmed)'}
                            </p>
                            {person.bio ? <p className="mt-2 text-pencil">{person.bio}</p> : null}
                        </div>
                    </Panel>

                    <Panel className="overflow-x-auto">
                        <table className="w-full text-sm">
                            <tbody>
                                {[
                                    [
                                        'Standing',
                                        person.standing.toUpperCase() +
                                            (person.suspended_until ? ` until ${person.suspended_until}` : ''),
                                    ],
                                    ['Last note', person.moderation_note ?? '—'],
                                    ['Roles', roles.map((role) => role.name).join(', ') || 'None'],
                                    ['Two-step sign-in', person.two_factor ? 'On' : 'Off'],
                                    ['Browsers signed in', String(sessions)],
                                    ['Mobile devices', String(devices)],
                                    ['Followers / following', `${person.followers_count} / ${person.following_count}`],
                                    ['Joined', person.joined],
                                    ['Last seen', person.last_seen ?? 'Never'],
                                ].map(([label, value]) => (
                                    <tr key={label} className="border-b-2 border-raised last:border-0">
                                        <th className="w-48 px-4 py-2 text-left font-medium text-pencil">{label}</th>
                                        <td className="px-4 py-2">{value}</td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </Panel>

                    <Panel className="p-4">
                        <h2 className="mb-3 font-display text-xl">History</h2>
                        {history.length === 0 ? <p className="text-sm text-pencil">No staff actions yet.</p> : null}
                        <ol className="grid gap-2 text-sm">
                            {history.map((entry) => (
                                <li key={entry.id} className="border-b-2 border-raised pb-2">
                                    <b>{entry.action}</b> by @{entry.actor ?? 'system'}{' '}
                                    <span className="font-dot text-pencil">· {entry.at}</span>
                                    {Object.keys(entry.details).length ? (
                                        <code className="mt-1 block text-xs break-all">
                                            {JSON.stringify(entry.details)}
                                        </code>
                                    ) : null}
                                </li>
                            ))}
                        </ol>
                    </Panel>
                </div>

                <div className="grid content-start gap-4">
                    {can('people.moderate') ? (
                        <>
                            {person.standing === 'suspended' ? (
                                <Button onClick={() => act('delete', '/suspension')}>Lift suspension</Button>
                            ) : (
                                <Panel className="p-4">
                                    <h3 className="mb-3 font-bold">Suspend</h3>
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
                                                    label="Days"
                                                    name="days"
                                                    type="number"
                                                    min={1}
                                                    max={365}
                                                    defaultValue={7}
                                                    required
                                                    error={errors.days}
                                                />
                                                <TextField
                                                    label="Reason (shown to staff)"
                                                    name="reason"
                                                    required
                                                    maxLength={500}
                                                    error={errors.reason}
                                                />
                                                <Button type="submit" disabled={processing}>
                                                    Suspend
                                                </Button>
                                            </>
                                        )}
                                    </Form>
                                </Panel>
                            )}
                            {person.standing === 'banned' ? (
                                <Button onClick={() => act('delete', '/ban')}>Lift ban</Button>
                            ) : (
                                <Panel className="p-4">
                                    <h3 className="mb-3 font-bold text-alert">Ban</h3>
                                    <Form
                                        action={`${base}/ban`}
                                        method="post"
                                        resetOnSuccess
                                        className="grid gap-3"
                                        options={{ preserveScroll: true }}
                                    >
                                        {({ errors, processing }) => (
                                            <>
                                                <TextField
                                                    label="Reason"
                                                    name="reason"
                                                    required
                                                    maxLength={500}
                                                    error={errors.reason}
                                                />
                                                <Button type="submit" disabled={processing}>
                                                    Ban and sign out
                                                </Button>
                                            </>
                                        )}
                                    </Form>
                                </Panel>
                            )}
                            <Button onClick={() => act('delete', '/sessions')}>Sign out everywhere</Button>
                            {person.two_factor ? (
                                <Button onClick={() => act('post', '/two-factor-reset')}>Reset two-step sign-in</Button>
                            ) : null}
                        </>
                    ) : null}
                    {can('people.verify') ? (
                        person.verified ? (
                            <Button onClick={() => act('delete', '/badge')}>Remove verified badge</Button>
                        ) : (
                            <Button variant="spot" onClick={() => act('post', '/badge')}>
                                Give verified badge
                            </Button>
                        )
                    ) : null}
                </div>
            </div>
        </DeskLayout>
    );
}
