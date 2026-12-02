import { Head, Link, router, usePage } from '@inertiajs/react';
import { Button, Card, Icon, buttonClass } from '@koma/ui';
import { useState } from 'react';

import AppShell from '../components/AppShell';
import { NoPosts, PostList } from '../components/Post';
import ProfileCard from '../components/ProfileCard';
import ScanButton from '../components/ScanButton';
import { BIOMETRIC_DONE, askBiometric, useNativeEvent } from '../native';
import type { Me as SignedIn, Post, Profile, SharedProps } from '../types';

export default function Me({
    me,
    profile,
    locked,
    posts,
    older,
}: {
    me: SignedIn;
    profile: Profile;
    locked: boolean;
    posts: Post[];
    older: number | null;
}) {
    const { native } = usePage<SharedProps>().props;
    const [signingOut, setSigningOut] = useState(false);

    function signOut() {
        router.post('/logout', {}, { onStart: () => setSigningOut(true), onFinish: () => setSigningOut(false) });
    }

    return (
        <AppShell>
            <Head title="Me" />

            <ProfileCard profile={profile} />

            <Link href="/me/card" className="k-card card-link">
                <span className="card-link__icon">
                    <Icon name="qr" size={22} />
                </span>
                <span className="card-link__text">
                    <b>Your fan card</b>
                    <span>Your 推し, your numbers, and a code friends scan to follow you.</span>
                </span>
                <Icon name="chevronRight" size={18} />
            </Link>

            <ScanButton block />

            <section className="section" aria-labelledby="my-posts">
                <div className="section__head">
                    <h2 id="my-posts" className="k-eyebrow">
                        Your posts
                    </h2>
                    <Link href="/create" className={buttonClass('primary', '', 'sm')}>
                        <Icon name="edit" size={15} />
                        New post
                    </Link>
                </div>
                <PostList
                    posts={posts}
                    older={older}
                    empty={<NoPosts title="Nothing posted yet">Reactions, theories and fan art you post show up here and on your profile.</NoPosts>}
                />
            </section>

            <Card title="On this phone">
                <dl className="rows">
                    <div className="rows__item">
                        <dt>Reminders</dt>
                        <dd>
                            <span className="rows__value">Your 推し’s birthday, and new episode days</span>
                        </dd>
                    </div>
                    {native ? <AppLockRow locked={locked} /> : null}
                </dl>
                <p className="k-hint rows__hint">
                    Reminders are set on the phone itself, not sent by a server. Turn them off in your phone’s Settings.
                </p>
            </Card>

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

/**
 * The Face ID / fingerprint lock. Turning it on asks for the face or finger first, so a fan can't
 * lock themselves out of an app their phone can't unlock.
 */
function AppLockRow({ locked }: { locked: boolean }) {
    const [asking, setAsking] = useState(false);

    useNativeEvent<{ success: boolean }>(BIOMETRIC_DONE, ({ success }) => {
        setAsking(false);
        if (success) {
            router.put('/settings/lock', { enabled: true }, { preserveScroll: true });
        }
    });

    return (
        <div className="rows__item">
            <dt>App lock</dt>
            <dd>
                <span className="rows__value">{locked ? 'Face ID or fingerprint' : 'Off'}</span>
                {locked ? (
                    <Button
                        size="sm"
                        variant="ghost"
                        onClick={() => router.put('/settings/lock', { enabled: false }, { preserveScroll: true })}
                    >
                        Turn off
                    </Button>
                ) : (
                    <Button
                        size="sm"
                        disabled={asking}
                        onClick={() => {
                            setAsking(true);
                            askBiometric('enable-lock').catch(() => setAsking(false));
                        }}
                    >
                        <Icon name="fingerprint" size={16} />
                        Turn on
                    </Button>
                )}
            </dd>
        </div>
    );
}
