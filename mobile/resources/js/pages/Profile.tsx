import { Head, router } from '@inertiajs/react';
import { Button, Icon } from '@koma/ui';
import { useState } from 'react';

import AppShell from '../components/AppShell';
import ProfileCard from '../components/ProfileCard';
import type { Profile as Fan } from '../types';

export default function Profile({ profile, following }: { profile: Fan; following: boolean }) {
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
        </AppShell>
    );
}
