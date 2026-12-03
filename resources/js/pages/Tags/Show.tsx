import { Head, InfiniteScroll, Link } from '@inertiajs/react';
import { Button, EmptyState, buttonClass, formatCount } from '@koma/ui';

import { PostCard } from '@/components/Post';
import AppLayout from '@/layouts/AppLayout';
import type { Post } from '@/types';

interface Tag {
    name: string;
    posts_count: number;
}

/**
 * A hashtag's posts, newest first. Like the home feed it brings strangers' posts to you, so posts
 * about episodes you haven't watched arrive covered.
 */
export default function Show({ tag, posts }: { tag: Tag; posts: { data: Post[] } }) {
    return (
        <AppLayout>
            <Head title={`#${tag.name}`} />
            <header className="k-page grid gap-1.5 pt-8 md:pt-12">
                <p className="k-eyebrow m-0">
                    <span className="font-jp">タグ</span> · Hashtag
                </p>
                <h1 className="m-0 text-[clamp(28px,4vw,40px)] leading-tight font-semibold tracking-[-0.03em] break-words">
                    #{tag.name}
                </h1>
                <p className="m-0 text-sm text-muted">
                    <span className="k-num">{formatCount(tag.posts_count)}</span>{' '}
                    {tag.posts_count === 1 ? 'post' : 'posts'}
                </p>
            </header>

            <main className="k-page mt-6 max-w-[640px] pb-16">
                {posts.data.length === 0 ? (
                    <EmptyState
                        title="Nothing here right now"
                        action={
                            <Link href="/create" className={buttonClass('primary', '', 'sm')}>
                                Write a post
                            </Link>
                        }
                    >
                        Posts with #{tag.name} show up here, newest first.
                    </EmptyState>
                ) : (
                    <InfiniteScroll
                        data="posts"
                        preserveUrl
                        buffer={600}
                        manualAfter={5}
                        className="k-post-feed"
                        itemsElement="#tag-items"
                        loading={<p className="m-0 py-4 text-center text-sm text-muted">Loading…</p>}
                        next={({ fetch, hasMore, loading, manualMode }) =>
                            hasMore && manualMode && !loading ? (
                                <Button variant="secondary" onClick={fetch}>
                                    Show older posts
                                </Button>
                            ) : null
                        }
                    >
                        {({ loading }) => (
                            <div id="tag-items" role="feed" aria-busy={loading} className="k-post-list">
                                {posts.data.map((post) => (
                                    <PostCard key={post.id} post={post} />
                                ))}
                            </div>
                        )}
                    </InfiniteScroll>
                )}
            </main>
        </AppLayout>
    );
}
