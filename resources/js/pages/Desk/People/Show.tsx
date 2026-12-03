import { Deferred, Form, Head, Link, router } from '@inertiajs/react';
import { Avatar, Button, Card, Icon, TextField, buttonClass } from '@koma/ui';
import type { ReactNode } from 'react';

import VerifiedBadge from '@/components/VerifiedBadge';
import DeskLayout, { StandingChip } from '@/layouts/DeskLayout';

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
    /** How many fans have blocked or muted them. The Desk never learns who. */
    blocked_by: number;
    muted_by: number;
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

/** The home feed's health for this person: counts and one timing, never what is in it. */
interface FeedHealth {
    following: number;
    following_capped: boolean;
    watching: number;
    watching_capped: boolean;
    dropped: number;
    posts_7d: number;
    newest_at: string | null;
    query_ms: number;
}

interface Props {
    person: Person;
    feed?: FeedHealth;
    roles: { id: number; name: string }[];
    history: Entry[];
    sessions: number;
    devices: number;
    permissions: string[];
    /** False for someone at or above the viewer's own rank, and for the viewer themself. */
    can_moderate: boolean;
}

export default function Show({ person, roles, history, sessions, devices, permissions, can_moderate, feed }: Props) {
    const can = (permission: string) => permissions.includes(permission);
    const base = `/desk/people/${person.id}`;
    const act = (method: 'post' | 'delete', path: string) =>
        router.visit(`${base}${path}`, { method, preserveScroll: true });

    const details: { label: string; value: ReactNode }[] = [
        {
            label: 'Standing',
            value: (
                <span className="flex flex-wrap items-center gap-2">
                    <StandingChip standing={person.standing} />
                    {person.suspended_until ? <span className="text-muted">until {person.suspended_until}</span> : null}
                </span>
            ),
        },
        { label: 'Last note', value: person.moderation_note ?? <span className="text-subtle">—</span> },
        {
            label: 'Roles',
            value: roles.map((role) => role.name).join(', ') || <span className="text-subtle">None</span>,
        },
        { label: 'Two-step sign-in', value: person.two_factor ? 'On' : 'Off' },
        { label: 'Browsers signed in', value: <span className="k-num">{sessions}</span> },
        { label: 'Mobile devices', value: <span className="k-num">{devices}</span> },
        {
            label: 'Followers / following',
            value: (
                <span className="k-num">
                    {person.followers_count} / {person.following_count}
                </span>
            ),
        },
        {
            label: 'Blocked / muted by',
            value: (
                <span className="k-num">
                    {person.blocked_by} / {person.muted_by} fans
                </span>
            ),
        },
        { label: 'Joined', value: person.joined },
        { label: 'Last seen', value: person.last_seen ?? 'Never' },
    ];

    return (
        <DeskLayout
            title={person.name}
            back={{ href: '/desk/people', label: 'People' }}
            actions={
                <Link href={`/@${person.handle}`} className={buttonClass('secondary', '', 'sm')}>
                    View public profile
                    <Icon name="arrowRight" size={14} />
                </Link>
            }
        >
            <Head title={`${person.name} · The Desk`} />
            <div className="grid gap-6 lg:grid-cols-[minmax(0,1fr)_340px]">
                <div className="grid min-w-0 content-start gap-6">
                    <Card>
                        <div className="flex gap-4">
                            <Avatar src={person.avatar_url} name={person.name} size={56} />
                            <div className="min-w-0 flex-1">
                                <p className="m-0 flex items-center gap-1.5 text-base font-semibold tracking-tight text-fg">
                                    <span className="truncate">{person.name}</span>
                                    {person.verified ? <VerifiedBadge /> : null}
                                </p>
                                <p className="m-0 font-mono text-xs text-subtle">
                                    @{person.handle} · #{person.id}
                                </p>
                                <p className="mt-2 mb-0 flex flex-wrap items-center gap-2 text-sm text-muted">
                                    <span className="break-all">{person.email}</span>
                                    {person.email_verified ? (
                                        <span className="k-chip k-chip--airing">Confirmed</span>
                                    ) : (
                                        <span className="k-chip border-transparent bg-warn-soft text-warn">
                                            Not confirmed
                                        </span>
                                    )}
                                </p>
                                {person.bio ? <p className="mt-3 mb-0 text-sm text-muted">{person.bio}</p> : null}
                            </div>
                        </div>
                    </Card>

                    <Card title="Details" padded={false}>
                        <dl className="m-0 divide-y divide-line">
                            {details.map(({ label, value }) => (
                                <div
                                    key={label}
                                    className="grid gap-1 px-4 py-2.5 text-sm sm:grid-cols-[176px_minmax(0,1fr)] sm:gap-4 sm:px-[18px]"
                                >
                                    <dt className="text-muted">{label}</dt>
                                    <dd className="m-0 min-w-0 text-fg">{value}</dd>
                                </div>
                            ))}
                        </dl>
                    </Card>

                    <Card title="Home feed" padded={false}>
                        <Deferred
                            data="feed"
                            fallback={<p className="m-0 px-[18px] py-6 text-sm text-muted">Measuring their feed…</p>}
                        >
                            {feed ? <FeedPanel feed={feed} /> : <span />}
                        </Deferred>
                    </Card>

                    <Card
                        title="History"
                        padded={false}
                        actions={<span className="k-num text-xs text-subtle">{history.length}</span>}
                    >
                        {history.length === 0 ? (
                            <p className="m-0 px-[18px] py-8 text-center text-sm text-muted">No staff actions yet.</p>
                        ) : null}
                        <ol className="m-0 list-none divide-y divide-line p-0">
                            {history.map((entry) => (
                                <li key={entry.id} className="px-4 py-3 text-sm sm:px-[18px]">
                                    <div className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
                                        <span>
                                            <code className="font-mono text-[13px] font-medium text-fg">
                                                {entry.action}
                                            </code>{' '}
                                            <span className="text-muted">by @{entry.actor ?? 'system'}</span>
                                        </span>
                                        <span className="font-mono text-xs text-subtle">{entry.at}</span>
                                    </div>
                                    {Object.keys(entry.details).length ? (
                                        <code className="mt-2 block rounded-sm bg-bg-raised px-2.5 py-1.5 font-mono text-xs break-all text-muted">
                                            {JSON.stringify(entry.details)}
                                        </code>
                                    ) : null}
                                </li>
                            ))}
                        </ol>
                    </Card>
                </div>

                <div className="grid content-start gap-4 lg:sticky lg:top-8">
                    {can('people.verify') ? (
                        <Card title="Verified badge">
                            <p className="mt-0 mb-3 text-sm text-muted">
                                {person.verified
                                    ? 'This account shows the verified seal next to its name.'
                                    : 'Marks this account as who it says it is.'}
                            </p>
                            {person.verified ? (
                                <Button className="w-full" onClick={() => act('delete', '/badge')}>
                                    Remove verified badge
                                </Button>
                            ) : (
                                <Button variant="primary" className="w-full" onClick={() => act('post', '/badge')}>
                                    Give verified badge
                                </Button>
                            )}
                        </Card>
                    ) : null}

                    {can_moderate ? (
                        <>
                            {person.standing === 'suspended' ? (
                                <Card title="Suspension">
                                    <p className="mt-0 mb-3 text-sm text-muted">
                                        Suspended{person.suspended_until ? ` until ${person.suspended_until}` : ''}.
                                    </p>
                                    <Button className="w-full" onClick={() => act('delete', '/suspension')}>
                                        Lift suspension
                                    </Button>
                                </Card>
                            ) : (
                                <Card title="Suspend">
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
                                                    className="k-num"
                                                    error={errors.days}
                                                />
                                                <TextField
                                                    label="Reason (shown to staff)"
                                                    name="reason"
                                                    required
                                                    maxLength={500}
                                                    error={errors.reason}
                                                />
                                                <Button type="submit" disabled={processing} className="mt-1 w-full">
                                                    Suspend
                                                </Button>
                                            </>
                                        )}
                                    </Form>
                                </Card>
                            )}

                            {person.standing === 'banned' ? (
                                <Card title="Ban">
                                    <p className="mt-0 mb-3 text-sm text-muted">Banned from Koma.</p>
                                    <Button className="w-full" onClick={() => act('delete', '/ban')}>
                                        Lift ban
                                    </Button>
                                </Card>
                            ) : (
                                <Card
                                    title={<span className="text-danger">Ban</span>}
                                    className="border-[color-mix(in_oklab,var(--k-danger)_32%,transparent)]"
                                >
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
                                                <Button
                                                    type="submit"
                                                    variant="danger"
                                                    disabled={processing}
                                                    className="mt-1 w-full"
                                                >
                                                    Ban and sign out
                                                </Button>
                                            </>
                                        )}
                                    </Form>
                                </Card>
                            )}

                            <Card title="Sign-in">
                                <div className="grid gap-2">
                                    <Button className="w-full" onClick={() => act('delete', '/sessions')}>
                                        Sign out everywhere
                                    </Button>
                                    {person.two_factor ? (
                                        <Button className="w-full" onClick={() => act('post', '/two-factor-reset')}>
                                            Reset two-step sign-in
                                        </Button>
                                    ) : null}
                                </div>
                            </Card>
                        </>
                    ) : null}
                </div>
            </div>
        </DeskLayout>
    );
}

/** Why someone's feed might be empty or slow, without showing a single post from it. */
function FeedPanel({ feed }: { feed: FeedHealth }) {
    const rows: { label: string; value: ReactNode }[] = [
        {
            label: 'Fans followed',
            value: (
                <span className="k-num">
                    {feed.following}
                    {feed.following_capped ? ' (only the first 2,000 are read)' : ''}
                </span>
            ),
        },
        {
            label: 'Series feeding it',
            value: (
                <span className="k-num">
                    {feed.watching}
                    {feed.watching_capped ? ' (only the latest 500 are read)' : ''}
                    {feed.dropped ? `, ${feed.dropped} dropped and left out` : ''}
                </span>
            ),
        },
        { label: 'Posts this week', value: <span className="k-num">{feed.posts_7d}</span> },
        { label: 'Newest post', value: feed.newest_at ?? <span className="text-subtle">Nothing yet</span> },
        { label: 'First page took', value: <span className="k-num">{feed.query_ms} ms</span> },
    ];

    return (
        <dl className="m-0 divide-y divide-line">
            {rows.map(({ label, value }) => (
                <div
                    key={label}
                    className="grid gap-1 px-4 py-2.5 text-sm sm:grid-cols-[176px_minmax(0,1fr)] sm:gap-4 sm:px-[18px]"
                >
                    <dt className="text-muted">{label}</dt>
                    <dd className="m-0 min-w-0 text-fg">{value}</dd>
                </div>
            ))}
        </dl>
    );
}
