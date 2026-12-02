import { Head, router } from '@inertiajs/react';
import { Button, Icon } from '@koma/ui';
import { useState } from 'react';

import AppShell from '../components/AppShell';
import { NoPosts, PostList } from '../components/Post';
import ProfileCard from '../components/ProfileCard';
import type { Profile as Fan, Post } from '../types';

export default function Profile({
    profile,
    following,
    posts,
    older,
}: {
    profile: Fan;
    following: boolean;
    posts: Post[];
    older: number | null;
}) {
    const [busy, setBusy] = useState(false);

    function toggleFollow() {
        const options = {
            preserveScroll: true,
            onStart: () => setBusy(true),
            onFinish: () => setBusy(false),
        };

        if (following) {
            router.delete(`/@${profile.handle}/follow`, options);
        } else {
            router.post(`/@${profile.handle}/follow`, {}, options);
        }
    }

    return (
        <AppShell title={`@${profile.handle}`} back="/me">
            <Head title={`${profile.name} (@${profile.handle})`} />

            <ProfileCard
                profile={profile}
                action={
                    <Button
                        variant={following ? 'secondary' : 'primary'}
                        aria-pressed={following}
                        disabled={busy}
                        onClick={toggleFollow}
                    >
                        {following ? <Icon name="check" size={16} strokeWidth={2.2} /> : <Icon name="plus" size={16} strokeWidth={2.2} />}
                        {following ? 'Following' : 'Follow'}
                    </Button>
                }
            />

            <section className="section" aria-labelledby="posts">
                <h2 id="posts" className="k-eyebrow">
                    Posts
                </h2>
                <PostList
                    posts={posts}
                    older={older}
                    empty={<NoPosts title="No posts yet">When {profile.name.split(' ')[0]} posts, it shows up here.</NoPosts>}
                />
            </section>
        </AppShell>
    );
}
