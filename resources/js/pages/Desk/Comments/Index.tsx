import { Form, Head, Link, router } from '@inertiajs/react';
import { Avatar, Button, Icon } from '@koma/ui';
import { useState } from 'react';

import { PostText, timeAgo } from '@/components/Post';
import VerifiedBadge from '@/components/VerifiedBadge';
import DeskLayout, { DeskEmpty } from '@/layouts/DeskLayout';
import type { Comment } from '@/types';

interface Filters {
    state: 'live' | 'removed';
    author: string;
}

/** Comments and replies for staff to review, newest first. Spoilers are never covered here. */
export default function Index({
    comments,
    older,
    filters,
}: {
    comments: Comment[];
    older: number | null;
    filters: Filters;
}) {
    const [loading, setLoading] = useState(false);
    const tab = (state: Filters['state']) =>
        `/desk/comments?${new URLSearchParams({ state, ...(filters.author ? { author: filters.author } : {}) })}`;

    return (
        <DeskLayout
            title="Comments"
            description="Comments and replies, newest first. Removing one hides it from the post; it can be restored."
        >
            <Head title="Comments · The Desk" />
            <div className="mb-4 flex flex-wrap items-center gap-3">
                <nav className="k-tabs" aria-label="Which comments">
                    <Link
                        href={tab('live')}
                        className="k-tab"
                        aria-current={filters.state === 'live' ? 'page' : undefined}
                    >
                        Live
                    </Link>
                    <Link
                        href={tab('removed')}
                        className="k-tab"
                        aria-current={filters.state === 'removed' ? 'page' : undefined}
                    >
                        Removed
                    </Link>
                </nav>
                <Form action="/desk/comments" method="get" className="ml-auto flex w-full gap-2 sm:w-auto">
                    <input type="hidden" name="state" value={filters.state} />
                    <label className="sr-only" htmlFor="author">
                        Author's handle
                    </label>
                    <input
                        id="author"
                        name="author"
                        defaultValue={filters.author}
                        placeholder="@handle"
                        className="k-input k-input--search h-9 text-sm sm:w-56"
                        type="search"
                    />
                    <Button type="submit" size="sm">
                        Filter
                    </Button>
                </Form>
            </div>

            {comments.length === 0 ? (
                <DeskEmpty title={filters.state === 'removed' ? 'Nothing removed' : 'No comments'}>
                    {filters.author
                        ? `Nothing from ${filters.author} here.`
                        : 'Comments show up here as fans write them.'}
                </DeskEmpty>
            ) : (
                <div className="grid max-w-[760px] gap-3">
                    {comments.map((comment) => (
                        <Review key={comment.id} comment={comment} />
                    ))}
                    {older ? (
                        <Button
                            className="justify-self-center"
                            disabled={loading}
                            onClick={() =>
                                router.reload({
                                    only: ['comments', 'older'],
                                    data: { before: older },
                                    onStart: () => setLoading(true),
                                    onFinish: () => setLoading(false),
                                })
                            }
                        >
                            {loading ? 'Loading…' : 'Older comments'}
                        </Button>
                    ) : null}
                </div>
            )}
        </DeskLayout>
    );
}

function Review({ comment }: { comment: Comment }) {
    const [removing, setRemoving] = useState(false);

    return (
        <div className="k-card overflow-hidden">
            <div className="k-comment p-4">
                <Avatar src={comment.author.avatar_url} name={comment.author.name} size={32} />
                <div className="k-comment__main">
                    <header className="k-comment__head">
                        <Link href={`/@${comment.author.handle}`} className="k-comment__name">
                            <span>{comment.author.name}</span>
                            {comment.author.verified ? <VerifiedBadge size={13} /> : null}
                        </Link>
                        <span className="k-comment__meta">
                            <span>@{comment.author.handle}</span>
                            <span aria-hidden="true">·</span>
                            <time dateTime={comment.posted_at}>{timeAgo(comment.posted_at)}</time>
                        </span>
                    </header>
                    {comment.body ? <PostText text={comment.body} className="k-comment__text" /> : null}
                    <div className="flex flex-wrap gap-2 pt-1">
                        <span className="k-chip">{comment.parent_id ? 'Reply' : 'Comment'}</span>
                        {comment.spoiler ? (
                            <span className="k-chip k-chip--warn">
                                <Icon name="eyeOff" size={13} />
                                Spoiler
                            </span>
                        ) : null}
                    </div>
                </div>
            </div>
            <div className="flex flex-wrap items-center gap-2 border-t border-line bg-surface-2 px-4 py-3">
                {comment.removed ? (
                    <>
                        <span className="k-chip k-chip--danger">
                            <Icon name="shield" size={13} />
                            {/* Track B (safety): held by Koma's rules until the Proof desk decides. */}
                            {comment.removed.held ? 'Held by a rule' : 'Removed'}
                        </span>
                        <span className="min-w-0 flex-1 text-sm text-muted">
                            {comment.removed.held
                                ? 'Waiting on the Proof desk. Restoring puts it up now.'
                                : (comment.removed.reason ?? 'No reason given')}
                        </span>
                        <Button
                            size="sm"
                            onClick={() =>
                                router.delete(`/desk/comments/${comment.id}/removal`, { preserveScroll: true })
                            }
                        >
                            Restore
                        </Button>
                    </>
                ) : removing ? (
                    <Form
                        action={`/desk/comments/${comment.id}/removal`}
                        method="post"
                        options={{ preserveScroll: true }}
                        className="flex w-full flex-wrap items-center gap-2"
                    >
                        {({ errors, processing }) => (
                            <>
                                <label className="sr-only" htmlFor={`reason-${comment.id}`}>
                                    Reason, kept in the audit log
                                </label>
                                <input
                                    id={`reason-${comment.id}`}
                                    name="reason"
                                    required
                                    maxLength={300}
                                    placeholder="Reason, kept in the audit log"
                                    className="k-input h-9 min-w-0 flex-1 text-sm"
                                    aria-invalid={errors.reason ? true : undefined}
                                    autoFocus
                                />
                                <Button size="sm" variant="ghost" onClick={() => setRemoving(false)}>
                                    Cancel
                                </Button>
                                <Button size="sm" type="submit" variant="danger" disabled={processing}>
                                    Remove
                                </Button>
                                {errors.reason ? <span className="k-error w-full">{errors.reason}</span> : null}
                            </>
                        )}
                    </Form>
                ) : (
                    <>
                        <Link
                            href={`/p/${comment.post_id}#comments`}
                            className="text-sm text-muted no-underline hover:text-fg"
                        >
                            Open the post
                        </Link>
                        <Button size="sm" variant="ghost" className="ml-auto" onClick={() => setRemoving(true)}>
                            <Icon name="trash" size={15} />
                            Remove
                        </Button>
                    </>
                )}
            </div>
        </div>
    );
}
