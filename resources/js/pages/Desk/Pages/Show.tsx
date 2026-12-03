import { Form, Head, Link, router } from '@inertiajs/react';
import { Button, Card, Icon, TextField, buttonClass } from '@koma/ui';

import { kindLabel } from '@/components/PageTile';
import PersonRow from '@/components/PersonRow';
import { PostCard, timeAgo } from '@/components/Post';
import DeskLayout, { DeskEmpty } from '@/layouts/DeskLayout';
import type { Post } from '@/types';
import type { PageDetail, PageManager, PageVerification } from '@/types/community';

interface Props {
    page: {
        id: number;
        detail: PageDetail;
        suspension: { at: string; by: string | null; reason: string | null } | null;
    };
    managers: PageManager[];
    verifications: PageVerification[];
    posts: Post[];
    can_verify: boolean;
    can_moderate: boolean;
}

/** A17: one page for staff: who runs it, what they sent for the badge, and its posts even while suspended. */
export default function Show({ page, managers, verifications, posts, can_verify, can_moderate }: Props) {
    const { detail, suspension } = page;
    const base = `/desk/pages/${page.id}`;
    const pending = verifications.find((request) => request.status === 'pending');

    return (
        <DeskLayout
            title={detail.name}
            back={{ href: '/desk/pages', label: 'Pages' }}
            actions={
                suspension ? null : (
                    <Link href={`/pages/${detail.slug}`} className={buttonClass('secondary', '', 'sm')}>
                        View the page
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
                            /pages/{detail.slug} · #{page.id}
                        </p>
                        <div className="mt-2 flex flex-wrap gap-1.5">
                            <span className="k-chip">{kindLabel(detail.kind)}</span>
                            {detail.verified ? <span className="k-chip">Verified</span> : null}
                            {suspension ? <span className="k-chip k-chip--danger">Suspended</span> : null}
                            <span className="k-chip">
                                <span className="k-num">{detail.followers_count}</span> followers
                            </span>
                        </div>
                        {detail.about ? <p className="mt-3 mb-0 text-sm text-muted">{detail.about}</p> : null}
                        {detail.website ? (
                            <p className="mt-2 mb-0 font-mono text-xs break-all text-muted">{detail.website}</p>
                        ) : null}
                    </Card>

                    {pending && can_verify ? <Review base={base} request={pending} /> : null}

                    <Card title="Badge requests" padded={false}>
                        {verifications.length === 0 ? (
                            <DeskEmpty title="No requests">The owner hasn't asked for the badge.</DeskEmpty>
                        ) : (
                            <ul className="m-0 list-none divide-y divide-line p-0">
                                {verifications.map((request) => (
                                    <li key={request.id} className="grid gap-1 px-4 py-3 text-sm sm:px-5">
                                        <span className="flex flex-wrap items-center gap-2">
                                            <span
                                                className={`k-chip${request.status === 'pending' ? ' k-chip--warn' : ''}`}
                                            >
                                                {request.status}
                                            </span>
                                            <span className="text-xs text-subtle">
                                                {timeAgo(request.requested_at)}
                                                {request.requested_by ? ` by @${request.requested_by}` : ''}
                                            </span>
                                        </span>
                                        <span className="break-words whitespace-pre-line">{request.evidence}</span>
                                        {request.note ? <span className="text-muted">Note: {request.note}</span> : null}
                                    </li>
                                ))}
                            </ul>
                        )}
                    </Card>

                    <Card title="Latest posts" padded={false}>
                        {posts.length === 0 ? (
                            <DeskEmpty title="No posts">Nothing has been posted as this page.</DeskEmpty>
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
                    <Card title="Managers" padded={false}>
                        <ul className="m-0 list-none divide-y divide-line p-0">
                            {managers.map((manager) => (
                                <li key={manager.person.id}>
                                    <PersonRow
                                        person={manager.person}
                                        compact
                                        note={manager.role === 'owner' ? 'Owner' : 'Manager'}
                                    />
                                </li>
                            ))}
                        </ul>
                    </Card>

                    {detail.verified && can_verify ? (
                        <Card title="Take the badge off">
                            <p className="mt-0 mb-3 text-sm text-muted">
                                For a page that turned out not to be who it said. The owner can ask again.
                            </p>
                            <Form
                                action={`${base}/verification`}
                                method="delete"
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
                                        <Button type="submit" disabled={processing} className="w-full">
                                            Remove the badge
                                        </Button>
                                    </>
                                )}
                            </Form>
                        </Card>
                    ) : null}

                    {can_moderate ? (
                        suspension ? (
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
                                    The page and its posts disappear for everyone but staff, its managers included,
                                    until it's lifted.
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
                                            <Button
                                                type="submit"
                                                variant="danger"
                                                disabled={processing}
                                                className="w-full"
                                            >
                                                Suspend the page
                                            </Button>
                                        </>
                                    )}
                                </Form>
                            </Card>
                        )
                    ) : null}
                </div>
            </div>
        </DeskLayout>
    );
}

/** Approve or decline the waiting request, with a note the owner sees. */
function Review({ base, request }: { base: string; request: PageVerification }) {
    return (
        <Card title="Waiting for a decision">
            <p className="mt-0 mb-1 text-xs text-subtle">
                Asked {timeAgo(request.requested_at)}
                {request.requested_by ? ` by @${request.requested_by}` : ''}
            </p>
            <p className="mt-0 mb-4 text-sm break-words whitespace-pre-line">{request.evidence}</p>
            <Form
                action={`${base}/verification`}
                method="post"
                resetOnSuccess
                className="grid gap-3"
                options={{ preserveScroll: true }}
            >
                {({ errors, processing }) => (
                    <>
                        <TextField
                            label="Note for the owner (optional)"
                            name="note"
                            maxLength={300}
                            error={errors.note}
                        />
                        <div className="flex flex-wrap gap-2">
                            <Button
                                type="submit"
                                name="decision"
                                value="approve"
                                variant="primary"
                                disabled={processing}
                            >
                                Verify the page
                            </Button>
                            <Button type="submit" name="decision" value="decline" disabled={processing}>
                                Decline
                            </Button>
                        </div>
                        {errors.decision ? <span className="k-error">{errors.decision}</span> : null}
                    </>
                )}
            </Form>
        </Card>
    );
}
