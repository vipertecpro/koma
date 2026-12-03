import { Form, Head, Link, router } from '@inertiajs/react';
import { Button, Card, Icon, TextArea, TextField } from '@koma/ui';
import { useState } from 'react';
import type { ReactNode } from 'react';

import PersonRow from '@/components/PersonRow';
import { timeAgo } from '@/components/Post';
import SiteLayout from '@/layouts/SiteLayout';
import { ClubVisibility } from '@/pages/Clubs/Create';
import type { ClubDetail, ClubMember, ClubNotice, ClubStanding, JoinRequest } from '@/types/community';

interface Settings {
    name: string;
    description: string;
    visibility: 'public' | 'private';
    series: string | null;
}

interface Props {
    club: ClubDetail;
    standing: ClubStanding;
    settings: Settings;
    requests: JoinRequest[];
    members: ClubMember[];
    next: string | null;
    notices: ClubNotice[];
}

const roleLabel = { owner: 'Owner', moderator: 'Moderator', member: 'Member' } as const;

/** C35: running a club. Moderators answer requests and keep the board; the owner also sets it up. */
export default function Manage({ club, standing, settings, requests, members, next, notices }: Props) {
    const owns = standing.role === 'owner';
    const base = `/clubs/${club.slug}`;

    return (
        <SiteLayout>
            <Head title={`Manage ${club.name}`} />
            <div className="k-page grid max-w-[880px] grid-cols-1 gap-8 pt-8 sm:pt-12">
                <header className="grid gap-2">
                    <Link
                        href={base}
                        className="flex items-center gap-1.5 text-sm text-muted no-underline hover:text-fg"
                    >
                        <Icon name="chevronLeft" size={14} />
                        {club.name}
                    </Link>
                    <h1 className="m-0 text-[clamp(26px,3.4vw,36px)] leading-tight font-semibold tracking-[-0.03em]">
                        Manage the club
                    </h1>
                    <p className="m-0 text-sm text-muted">
                        {owns
                            ? 'You own this club: its settings, its team and who it belongs to are yours to decide.'
                            : 'As a moderator you let people in, keep the notice board and look after members.'}
                    </p>
                </header>

                <Requests base={base} requests={requests} privateClub={club.private} />
                <Notices base={base} notices={notices} />
                <Members base={base} members={members} next={next} owns={owns} />
                {owns ? <SettingsForm base={base} settings={settings} /> : null}
                {owns ? <Handover base={base} members={members} /> : null}
            </div>
        </SiteLayout>
    );
}

function Section({ id, title, hint, children }: { id: string; title: string; hint?: string; children: ReactNode }) {
    return (
        <section id={id} aria-labelledby={`${id}-heading`} className="grid scroll-mt-24 gap-3">
            <div>
                <h2 id={`${id}-heading`} className="m-0 text-base font-semibold tracking-tight">
                    {title}
                </h2>
                {hint ? <p className="mt-1 mb-0 text-sm text-muted">{hint}</p> : null}
            </div>
            {children}
        </section>
    );
}

function Requests({ base, requests, privateClub }: { base: string; requests: JoinRequest[]; privateClub: boolean }) {
    if (!privateClub && requests.length === 0) {
        return null;
    }

    return (
        <Section
            id="requests"
            title={`Asking to join${requests.length ? ` (${requests.length})` : ''}`}
            hint="People can see the club exists, but only members read it. Let in the ones you know."
        >
            {requests.length === 0 ? (
                <p className="m-0 text-sm text-muted">Nobody is waiting.</p>
            ) : (
                <Card padded={false} className="overflow-hidden">
                    <ul className="m-0 list-none divide-y divide-line p-0">
                        {requests.map((request) => (
                            <li key={request.person.id}>
                                <PersonRow
                                    person={request.person}
                                    note={request.message || `Asked ${timeAgo(request.asked_at)}`}
                                    action={
                                        <div className="flex shrink-0 gap-2">
                                            <Button
                                                size="sm"
                                                variant="primary"
                                                onClick={() =>
                                                    router.post(
                                                        `${base}/requests/${request.person.id}/approval`,
                                                        {},
                                                        { preserveScroll: true },
                                                    )
                                                }
                                            >
                                                Let in
                                            </Button>
                                            <Button
                                                size="sm"
                                                onClick={() =>
                                                    router.delete(`${base}/requests/${request.person.id}`, {
                                                        preserveScroll: true,
                                                    })
                                                }
                                            >
                                                Decline
                                            </Button>
                                        </div>
                                    }
                                />
                            </li>
                        ))}
                    </ul>
                </Card>
            )}
        </Section>
    );
}

function Notices({ base, notices }: { base: string; notices: ClubNotice[] }) {
    return (
        <Section id="notices" title="Notice board" hint="Short notes every member sees first. Pinned ones stay put.">
            <Card>
                <Form
                    action={`${base}/notices`}
                    method="post"
                    resetOnSuccess
                    transform={(data) => ({ ...data, pinned: data.pinned === '1' })}
                    options={{ preserveScroll: true }}
                    className="grid gap-3"
                >
                    {({ errors, processing }) => (
                        <>
                            <TextField label="Title" name="title" required maxLength={120} error={errors.title} />
                            <TextArea
                                label="Notice"
                                name="body"
                                required
                                maxLength={1000}
                                rows={3}
                                error={errors.body}
                            />
                            <div className="flex flex-wrap items-center justify-between gap-3">
                                <label className="flex cursor-pointer items-center gap-2 text-sm">
                                    <input type="checkbox" name="pinned" value="1" className="k-check" />
                                    Pin it to the top
                                </label>
                                <Button type="submit" variant="primary" disabled={processing}>
                                    Post the notice
                                </Button>
                            </div>
                        </>
                    )}
                </Form>
            </Card>
            {notices.length ? (
                <Card padded={false} className="overflow-hidden">
                    <ul className="m-0 list-none divide-y divide-line p-0">
                        {notices.map((notice) => (
                            <li key={notice.id} className="flex items-start gap-3 px-4 py-3 sm:px-5">
                                <div className="min-w-0 flex-1">
                                    <p className="m-0 flex items-center gap-1.5 text-sm font-medium">
                                        {notice.pinned ? <span className="k-chip">Pinned</span> : null}
                                        <span className="truncate">{notice.title}</span>
                                    </p>
                                    <p className="m-0 mt-0.5 line-clamp-2 text-sm text-muted">{notice.body}</p>
                                </div>
                                <Button
                                    size="sm"
                                    variant="ghost"
                                    aria-label={`Take down “${notice.title}”`}
                                    onClick={() => {
                                        if (window.confirm('Take this notice down?')) {
                                            router.delete(`${base}/notices/${notice.id}`, { preserveScroll: true });
                                        }
                                    }}
                                >
                                    <Icon name="trash" size={15} />
                                </Button>
                            </li>
                        ))}
                    </ul>
                </Card>
            ) : null}
        </Section>
    );
}

function Members({
    base,
    members,
    next,
    owns,
}: {
    base: string;
    members: ClubMember[];
    next: string | null;
    owns: boolean;
}) {
    const [loading, setLoading] = useState(false);

    return (
        <Section
            id="members"
            title="Members"
            hint="Newest first. Moderators can remove members; the owner picks the moderators."
        >
            <Card padded={false} className="overflow-hidden">
                <ul className="m-0 list-none divide-y divide-line p-0">
                    {members.map((member) => (
                        <li key={member.person.id}>
                            <PersonRow
                                person={member.person}
                                note={`${roleLabel[member.role]} · joined ${timeAgo(member.joined_at)}`}
                                action={<MemberActions base={base} member={member} owns={owns} />}
                            />
                        </li>
                    ))}
                </ul>
            </Card>
            {next ? (
                <Button
                    className="justify-self-center"
                    disabled={loading}
                    onClick={() =>
                        router.reload({
                            only: ['members', 'next'],
                            data: { before: next },
                            onStart: () => setLoading(true),
                            onFinish: () => setLoading(false),
                        })
                    }
                >
                    {loading ? 'Loading…' : 'Older members'}
                </Button>
            ) : null}
        </Section>
    );
}

function MemberActions({ base, member, owns }: { base: string; member: ClubMember; owns: boolean }) {
    if (member.role === 'owner' || (!owns && member.role === 'moderator')) {
        return null;
    }
    const url = `${base}/members/${member.person.id}`;

    return (
        <div className="flex shrink-0 gap-2">
            {owns ? (
                <Button
                    size="sm"
                    onClick={() =>
                        router.put(
                            url,
                            { role: member.role === 'moderator' ? 'member' : 'moderator' },
                            { preserveScroll: true },
                        )
                    }
                >
                    {member.role === 'moderator' ? 'Step down' : 'Make moderator'}
                </Button>
            ) : null}
            <Button
                size="sm"
                variant="ghost"
                onClick={() => {
                    if (window.confirm(`Remove @${member.person.handle} from the club?`)) {
                        router.delete(url, { preserveScroll: true });
                    }
                }}
            >
                Remove
            </Button>
        </div>
    );
}

function SettingsForm({ base, settings }: { base: string; settings: Settings }) {
    return (
        <Section id="settings" title="Settings" hint="Only the owner sees these.">
            <Card>
                <Form action={base} method="put" options={{ preserveScroll: true }} className="grid gap-4">
                    {({ errors, processing }) => (
                        <>
                            <TextField
                                label="Name"
                                name="name"
                                required
                                maxLength={60}
                                defaultValue={settings.name}
                                error={errors.name}
                            />
                            <TextArea
                                label="What it's about"
                                name="description"
                                maxLength={500}
                                rows={3}
                                defaultValue={settings.description}
                                error={errors.description}
                            />
                            <TextField
                                label="Series (optional)"
                                name="series"
                                hint="The series' address on Koma, like frieren-beyond-journeys-end."
                                maxLength={120}
                                defaultValue={settings.series ?? ''}
                                error={errors.series}
                            />
                            <ClubVisibility value={settings.visibility} error={errors.visibility} />
                            <Button
                                type="submit"
                                variant="primary"
                                disabled={processing}
                                className="justify-self-start"
                            >
                                Save
                            </Button>
                        </>
                    )}
                </Form>
            </Card>
        </Section>
    );
}

function Handover({ base, members }: { base: string; members: ClubMember[] }) {
    const candidates = members.filter((member) => member.role !== 'owner');

    return (
        <Section
            id="handover"
            title="Hand the club over"
            hint="The new owner takes over the settings and the team. You stay on as a moderator."
        >
            <Card>
                {candidates.length === 0 ? (
                    <p className="m-0 text-sm text-muted">Once someone else joins, you can hand the club to them.</p>
                ) : (
                    <Form
                        action={`${base}/owner`}
                        method="post"
                        options={{ preserveScroll: true }}
                        transform={(data) => ({ user: Number(data.user) })}
                        onBefore={() => window.confirm('Hand the club over? Only the new owner can give it back.')}
                        className="flex flex-wrap items-end gap-3"
                    >
                        {({ errors, processing }) => (
                            <>
                                <label className="grid min-w-0 flex-1 gap-1.5 text-sm">
                                    <span className="font-medium">New owner</span>
                                    <select name="user" required className="k-select h-10" defaultValue="">
                                        <option value="" disabled>
                                            Pick a member
                                        </option>
                                        {candidates.map((member) => (
                                            <option key={member.person.id} value={member.person.id}>
                                                {member.person.name} (@{member.person.handle})
                                            </option>
                                        ))}
                                    </select>
                                    {errors.user ? <span className="k-error">{errors.user}</span> : null}
                                </label>
                                <Button type="submit" variant="danger" disabled={processing}>
                                    Hand it over
                                </Button>
                            </>
                        )}
                    </Form>
                )}
            </Card>
        </Section>
    );
}
