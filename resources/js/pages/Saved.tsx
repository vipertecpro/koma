import { Head, InfiniteScroll, Link } from '@inertiajs/react';
import { Button, EmptyState, buttonClass } from '@koma/ui';

import { PostCard } from '@/components/Post';
import AppLayout from '@/layouts/AppLayout';
import type { Post } from '@/types';

/** The posts a fan saved, newest saved first. Nobody else can see this list. */
export default function Saved({ saved }: { saved: { data: Post[] } }) {
    return (
        <AppLayout>
            <Head title="Saved" />
            <header className="k-page grid gap-1.5 pt-8 md:pt-12">
                <p className="k-eyebrow m-0">
                    <span className="font-jp">保存</span> · Only you can see this
                </p>
                <h1 className="m-0 text-[clamp(28px,4vw,40px)] leading-tight font-semibold tracking-[-0.03em]">
                    Saved
                </h1>
            </header>

            <main className="k-page mt-6 max-w-[640px] pb-16">
                {saved.data.length === 0 ? (
                    <EmptyState
                        title="Nothing saved yet"
                        action={
                            <Link href="/home" className={buttonClass('primary', '', 'sm')}>
                                Go to your feed
                            </Link>
                        }
                    >
                        Tap the bookmark under any post to keep it here for later.
                    </EmptyState>
                ) : (
                    <InfiniteScroll
                        data="saved"
                        preserveUrl
                        buffer={600}
                        manualAfter={5}
                        className="k-post-feed"
                        itemsElement="#saved-items"
                        loading={<p className="m-0 py-4 text-center text-sm text-muted">Loading…</p>}
                        next={({ fetch, hasMore, loading, manualMode }) =>
                            hasMore && manualMode && !loading ? (
                                <Button variant="secondary" onClick={fetch}>
                                    Show more
                                </Button>
                            ) : null
                        }
                    >
                        {({ loading }) => (
                            <div id="saved-items" role="feed" aria-busy={loading} className="k-post-list">
                                {saved.data.map((post) => (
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
