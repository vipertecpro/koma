import { Link } from '@inertiajs/react';
import { Icon } from '@koma/ui';

import { Discussion } from '@/components/Comments';
import { PostCard } from '@/components/Post';
import AppLayout from '@/layouts/AppLayout';
import type { Discussion as Comments, Post, Replies } from '@/types';

/**
 * One post on its own page: what a shared link opens. Its title and preview come from the server;
 * its comments arrive just after.
 */
export default function Show({
    post,
    discussion,
    thread,
}: {
    post: Post;
    discussion?: Comments;
    thread?: Replies | null;
}) {
    return (
        <AppLayout>
            <div className="k-page grid max-w-[680px] gap-4 pt-6">
                <Link
                    href={`/@${post.author.handle}`}
                    className="inline-flex items-center gap-1.5 justify-self-start text-sm text-muted no-underline hover:text-fg"
                >
                    <Icon name="chevronLeft" size={15} />
                    More from @{post.author.handle}
                </Link>
                <div className="k-post-list">
                    <PostCard post={post} large />
                </div>
                {post.series && post.episode ? (
                    <Link
                        href={`/series/${post.series.slug}/ep/${post.episode}`}
                        className="inline-flex items-center gap-1.5 justify-self-start text-sm text-muted no-underline hover:text-fg"
                    >
                        Everything about {post.series.title} episode {post.episode}
                        <Icon name="chevronRight" size={15} />
                    </Link>
                ) : null}
                <Discussion post={post} discussion={discussion} thread={thread} />
            </div>
        </AppLayout>
    );
}
