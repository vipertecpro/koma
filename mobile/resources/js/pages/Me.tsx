import { Head, router } from '@inertiajs/react';
import { Button, Panel } from '@koma/ui';
import { useState } from 'react';

import AppShell from '../components/AppShell';
import Icon from '../components/Icon';
import ProfileCard from '../components/ProfileCard';
import type { Me as SignedIn, Profile } from '../types';

export default function Me({ me, profile }: { me: SignedIn; profile: Profile }) {
    const [signingOut, setSigningOut] = useState(false);

    function signOut() {
        router.post('/logout', {}, { onStart: () => setSigningOut(true), onFinish: () => setSigningOut(false) });
    }

    return (
        <AppShell>
            <Head title="Me" />

            <ProfileCard profile={profile} />

            <Panel as="section" caption="Account" className="account">
                <dl className="account__facts">
                    <dt>Email</dt>
                    <dd>
                        {me.email}
                        {me.verified_email ? null : <span className="k-chip account__chip">Not verified</span>}
                    </dd>
                    <dt>Two-step sign-in</dt>
                    <dd>{me.two_factor ? 'On' : 'Off'}</dd>
                </dl>
                <p className="account__hint">Edit your profile and security settings on the web for now.</p>
                <Button onClick={signOut} disabled={signingOut}>
                    <Icon name="logout" size={20} />
                    {signingOut ? 'Signing out…' : 'Sign out'}
                </Button>
            </Panel>
        </AppShell>
    );
}
