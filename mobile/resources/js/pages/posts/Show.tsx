import { Head, Link } from '@inertiajs/react';
import { Icon } from '@koma/ui';

import AppShell from '../../components/AppShell';
import { PostCard } from '../../components/Post';
import type { Post } from '../../types';

/** One post on its own screen: where "Show anyway" and shared links lead. */
export default function Show({ post }: { post: Post }) {
    return (
        <AppShell title="Post" back={`/@${post.author.handle}`}>
            <Head title={`${post.author.name} on Koma`} />
            <div className="k-post-list">
                <PostCard post={post} large />
            </div>
            {post.series && post.episode ? (
                <Link href={`/series/${post.series.slug}/episodes/${post.episode}`} className="k-card card-link">
                    <span className="card-link__icon">
                        <Icon name="message" size={22} />
                    </span>
                    <span className="card-link__text">
                        <b>Episode {post.episode}</b>
                        <span>Everything fans posted about {post.series.title} episode {post.episode}.</span>
                    </span>
                    <Icon name="chevronRight" size={18} />
                </Link>
            ) : null}
        </AppShell>
    );
}
