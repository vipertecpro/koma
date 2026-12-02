import { Head, Link, router } from '@inertiajs/react';
import { Avatar, Balloon, Button, Panel, buttonClass } from '@koma/ui';
import { useState } from 'react';

import AppShell from '../components/AppShell';
import type { Me } from '../types';

type OfflineReason = 'ca_missing' | 'unreachable' | 'http_error' | 'bad_payload';

type ApiStatus =
    | { online: true; url: string; app: string; api: string; version: string; laravelRust: string }
    | { online: false; url: string; reason: OfflineReason; status: number | null };

/**
 * The first screen. Guests get a welcome and the way in; signed-in fans get a greeting. Both
 * keep the API status panel from M0, so a device that can't reach the server says so here.
 */
export default function Home({ api, me }: { api: ApiStatus; me: Me | null }) {
    const [checking, setChecking] = useState(false);

    function checkAgain() {
        router.reload({
            only: ['api'],
            onStart: () => setChecking(true),
            onFinish: () => setChecking(false),
        });
    }

    return (
        <AppShell>
            <Head title="Home" />

            {me ? (
                <section className="greeting">
                    <Avatar src={me.avatar_url} name={me.name} size={56} />
                    <Balloon>Okaeri, {me.name.split(' ')[0]}!</Balloon>
                </section>
            ) : (
                <section className="welcome">
                    <p className="welcome__text">
                        Welcome to Koma, a social network for anime fans. Sign in with your Koma account to see your
                        profile and the fans you follow.
                    </p>
                    <Link href="/login" className={buttonClass('spot')}>
                        Sign in
                    </Link>
                </section>
            )}

            {me ? (
                <Panel tone="light" className="placeholder">
                    <p className="k-hand">Your feed arrives in milestone 3. Nothing has been drawn here yet!</p>
                </Panel>
            ) : null}

            <Panel as="section" caption="API status" className="api-status" aria-live="polite">
                {api.online ? <Connected api={api} /> : <Offline api={api} />}

                <Button onClick={checkAgain} disabled={checking}>
                    {checking ? 'Checking…' : 'Check again'}
                </Button>
            </Panel>
        </AppShell>
    );
}

function Connected({ api }: { api: Extract<ApiStatus, { online: true }> }) {
    return (
        <>
            <p className="api-status__state">
                <span className="k-chip api-status__chip api-status__chip--ok">Connected</span>
            </p>

            <dl className="api-status__facts">
                <dt>API</dt>
                <dd className="k-dot">
                    {api.api} · {api.version}
                </dd>
                <dt>Laravel for Rust</dt>
                <dd className="k-dot">{api.laravelRust}</dd>
                <dt>Server</dt>
                <dd className="k-dot">{api.url}</dd>
            </dl>
        </>
    );
}

function Offline({ api }: { api: Extract<ApiStatus, { online: false }> }) {
    const reasons: Record<OfflineReason, string> = {
        unreachable: 'No answer from the server. It may be down, or this device may not be able to reach it.',
        http_error: `The server answered with HTTP ${api.status}.`,
        bad_payload: "The server answered, but not with Koma's API details.",
        ca_missing: 'The CA bundle set in KOMA_API_CA is not on this device.',
    };

    return (
        <>
            <p className="api-status__state">
                <span className="k-chip api-status__chip api-status__chip--alert">Offline</span>
            </p>

            <p className="api-status__reason">{reasons[api.reason]}</p>

            <dl className="api-status__facts">
                <dt>Server</dt>
                <dd className="k-dot">{api.url}</dd>
            </dl>
        </>
    );
}
