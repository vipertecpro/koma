import { Head, router } from '@inertiajs/react';
import { Button, Card, Icon } from '@koma/ui';
import { useState } from 'react';

import AppShell from '../components/AppShell';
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

            <Card title="Account">
                <dl className="rows">
                    <div className="rows__item">
                        <dt>Email</dt>
                        <dd>
                            <span className="rows__value">{me.email}</span>
                            {me.verified_email ? null : <span className="k-chip chip--warn">Not verified</span>}
                        </dd>
                    </div>
                    <div className="rows__item">
                        <dt>Two-step sign-in</dt>
                        <dd>
                            {me.two_factor ? (
                                <span className="k-chip k-chip--airing">On</span>
                            ) : (
                                <span className="rows__value">Off</span>
                            )}
                        </dd>
                    </div>
                </dl>
                <p className="k-hint rows__hint">Edit your profile and security settings on the web for now.</p>
            </Card>

            <Button className="k-button--block" onClick={signOut} disabled={signingOut}>
                <Icon name="logout" size={18} />
                {signingOut ? 'Signing out…' : 'Sign out'}
            </Button>
        </AppShell>
    );
}
