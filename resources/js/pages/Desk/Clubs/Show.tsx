import { Form, Head, Link, router } from '@inertiajs/react';
import { Button, Card, Icon, TextField, buttonClass } from '@koma/ui';

import PersonRow from '@/components/PersonRow';
import { PostCard } from '@/components/Post';
import DeskLayout, { DeskEmpty } from '@/layouts/DeskLayout';
import type { Post } from '@/types';
import type { ClubDetail, ClubMember } from '@/types/community';

interface Props {
    club: {
        id: number;
        detail: ClubDetail;
        suspension: { at: string; by: string | null; reason: string | null } | null;
    };
    team: ClubMember[];
    requests_count: number;
    posts: Post[];
    can_transfer: boolean;
}

const roleLabel = { owner: 'Owner', moderator: 'Moderator', member: 'Member' } as const;

/** A16: one club for staff. Its posts show here even when the club is private or suspended. */
export default function Show({ club, team, requests_count, posts, can_transfer }: Props) {
    const { detail, suspension } = club;
    const base = `/desk/clubs/${club.id}`;

    return (
        <DeskLayout
            title={detail.name}
            back={{ href: '/desk/clubs', label: 'Clubs' }}
            actions={
                suspension ? null : (
                    <Link href={`/clubs/${detail.slug}`} className={buttonClass('secondary', '', 'sm')}>
                        View the club
                        <Icon name="arrowRight" size={14} />
                    </Link>
                )
            }
        >
            <Head title={`${detail.name} · The Desk`} />
            <div className="grid gap-6 lg:grid-cols-[minmax(0,1fr)_340px]">
                <div className="grid min-w-0 content-start gap-6">
                    <Card>
                        <p className="m-0 font-mono text-xs text-subtle">
                            /clubs/{detail.slug} · #{club.id}
                        </p>
                        <div className="mt-2 flex flex-wrap gap-1.5">
                            {detail.private ? (
                                <span className="k-chip">
                                    <Icon name="lock" size={12} />
                                    Private
                                </span>
                            ) : (
                                <span className="k-chip">Public</span>
                            )}
                            {suspension ? <span className="k-chip k-chip--danger">Suspended</span> : null}
                            <span className="k-chip">
                                <span className="k-num">{detail.members_count}</span> members
                            </span>
                            {requests_count ? (
                                <span className="k-chip">
                                    <span className="k-num">{requests_count}</span> waiting
                                </span>
                            ) : null}
                        </div>
                        {detail.description ? (
                            <p className="mt-3 mb-0 text-sm text-muted">{detail.description}</p>
                        ) : null}
                        {detail.series ? (
                            <p className="mt-2 mb-0 text-sm text-muted">About {detail.series.title}</p>
                        ) : null}
                    </Card>

                    <Card title="Latest posts" padded={false}>
                        {posts.length === 0 ? (
                            <DeskEmpty title="No posts">Nothing has been posted in this club.</DeskEmpty>
                        ) : (
                            <div className="grid gap-3 p-3">
                                {posts.map((post) => (
                                    <div key={post.id} className="k-card overflow-hidden">
                                        <PostCard post={{ ...post, is_own: false }} />
                                    </div>
                                ))}
                            </div>
                        )}
                    </Card>
                </div>

                <div className="grid content-start gap-6">
                    <Card title="Team" padded={false}>
                        <ul className="m-0 list-none divide-y divide-line p-0">
                            {team.map((member) => (
                                <li key={member.person.id}>
                                    <PersonRow person={member.person} compact note={roleLabel[member.role]} />
                                </li>
                            ))}
                        </ul>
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
                                The club disappears for everyone but staff, members included, until it's lifted.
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
                                            Suspend the club
                                        </Button>
                                    </>
                                )}
                            </Form>
                        </Card>
                    )}

                    {can_transfer ? (
                        <Card title="Hand it to another member">
                            <p className="mt-0 mb-3 text-sm text-muted">
                                For a club whose owner has gone quiet or broken the rules. The owner becomes a
                                moderator.
                            </p>
                            <Form
                                action={`${base}/owner`}
                                method="post"
                                resetOnSuccess
                                className="grid gap-3"
                                options={{ preserveScroll: true }}
                            >
                                {({ errors, processing }) => (
                                    <>
                                        <TextField
                                            label="New owner's handle"
                                            name="handle"
                                            required
                                            maxLength={31}
                                            placeholder="@handle"
                                            error={errors.handle}
                                        />
                                        <TextField
                                            label="Reason (shown to staff)"
                                            name="reason"
                                            required
                                            maxLength={300}
                                            error={errors.reason}
                                        />
                                        <Button type="submit" disabled={processing} className="w-full">
                                            Transfer ownership
                                        </Button>
                                    </>
                                )}
                            </Form>
                        </Card>
                    ) : null}
                </div>
            </div>
        </DeskLayout>
    );
}
