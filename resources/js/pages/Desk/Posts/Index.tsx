import { Form, Head, Link, router } from '@inertiajs/react';
import { Button, Icon } from '@koma/ui';
import { useState } from 'react';

import { PostCard } from '@/components/Post';
import DeskLayout, { DeskEmpty } from '@/layouts/DeskLayout';
import type { Post } from '@/types';

interface Filters {
    state: 'live' | 'removed';
    author: string;
}

/** Posts for staff to review, newest first. Spoilers are never covered here. */
export default function Index({ posts, older, filters }: { posts: Post[]; older: number | null; filters: Filters }) {
    const [loading, setLoading] = useState(false);
    const tab = (state: Filters['state']) =>
        `/desk/posts?${new URLSearchParams({ state, ...(filters.author ? { author: filters.author } : {}) })}`;

    return (
        <DeskLayout
            title="Posts"
            description="What fans have posted, newest first. Removing one keeps it, so it can be restored."
        >
            <Head title="Posts · The Desk" />
            <div className="mb-4 flex flex-wrap items-center gap-3">
                <nav className="k-tabs" aria-label="Which posts">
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
                <Form action="/desk/posts" method="get" className="ml-auto flex w-full gap-2 sm:w-auto">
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

            {posts.length === 0 ? (
                <DeskEmpty title={filters.state === 'removed' ? 'Nothing removed' : 'No posts'}>
                    {filters.author ? `Nothing from ${filters.author} here.` : 'Posts show up here as fans write them.'}
                </DeskEmpty>
            ) : (
                <div className="grid max-w-[760px] gap-3">
                    {posts.map((post) => (
                        <Review key={post.id} post={post} />
                    ))}
                    {older ? (
                        <Button
                            className="justify-self-center"
                            disabled={loading}
                            onClick={() =>
                                router.reload({
                                    only: ['posts', 'older'],
                                    data: { before: older },
                                    onStart: () => setLoading(true),
                                    onFinish: () => setLoading(false),
                                })
                            }
                        >
                            {loading ? 'Loading…' : 'Older posts'}
                        </Button>
                    ) : null}
                </div>
            )}
        </DeskLayout>
    );
}

function Review({ post }: { post: Post }) {
    const [removing, setRemoving] = useState(false);

    return (
        <div className="k-card overflow-hidden">
            <PostCard post={{ ...post, removed: null, is_own: false }} readOnly />
            <div className="flex flex-wrap items-center gap-2 border-t border-line bg-surface-2 px-4 py-3">
                {post.removed ? (
                    <>
                        <span className="k-chip k-chip--danger">
                            <Icon name="shield" size={13} />
                            {/* Track B (safety): held by Koma's rules until the Proof desk decides. */}
                            {post.removed.held ? 'Held by a rule' : 'Removed'}
                        </span>
                        <span className="min-w-0 flex-1 text-sm text-muted">
                            {post.removed.held
                                ? 'Waiting on the Proof desk. Restoring puts it up now.'
                                : (post.removed.reason ?? 'No reason given')}
                        </span>
                        <Button
                            size="sm"
                            onClick={() => router.delete(`/desk/posts/${post.id}/removal`, { preserveScroll: true })}
                        >
                            Restore
                        </Button>
                    </>
                ) : removing ? (
                    <Form
                        action={`/desk/posts/${post.id}/removal`}
                        method="post"
                        options={{ preserveScroll: true }}
                        className="flex w-full flex-wrap items-center gap-2"
                    >
                        {({ errors, processing }) => (
                            <>
                                <label className="sr-only" htmlFor={`reason-${post.id}`}>
                                    Reason, shown to the author
                                </label>
                                <input
                                    id={`reason-${post.id}`}
                                    name="reason"
                                    required
                                    maxLength={300}
                                    placeholder="Reason, shown to the author"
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
                        <Link href={`/p/${post.id}`} className="text-sm text-muted no-underline hover:text-fg">
                            Open post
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
