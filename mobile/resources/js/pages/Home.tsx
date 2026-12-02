import { Head, router } from '@inertiajs/react';
import { Button, Panel, Wordmark } from '@koma/ui';
import { useState } from 'react';

type OfflineReason = 'ca_missing' | 'unreachable' | 'http_error' | 'bad_payload';

type ApiStatus =
    | { online: true; url: string; app: string; api: string; version: string; laravelRust: string }
    | { online: false; url: string; reason: OfflineReason; status: number | null };

export default function Home({ api }: { api: ApiStatus }) {
    const [checking, setChecking] = useState(false);

    function checkAgain() {
        router.reload({
            only: ['api'],
            onStart: () => setChecking(true),
            onFinish: () => setChecking(false),
        });
    }

    return (
        <>
            <Head title="Home" />

            <main className="home">
                <h1 className="home__title">
                    <Wordmark size={48} />
                </h1>

                <p className="home__welcome">
                    Welcome to Koma, a social network for anime fans. This first build of the app only checks that it
                    can reach Koma's server.
                </p>

                <Panel as="section" caption="API status" className="api-status" aria-live="polite">
                    {api.online ? <Connected api={api} /> : <Offline api={api} />}

                    <Button onClick={checkAgain} disabled={checking}>
                        {checking ? 'Checking…' : 'Check again'}
                    </Button>
                </Panel>
            </main>
        </>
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
