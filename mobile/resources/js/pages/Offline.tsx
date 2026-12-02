import { Head, router } from '@inertiajs/react';
import { Button, Icon } from '@koma/ui';
import { useState } from 'react';

import AppShell from '../components/AppShell';

type Reason = 'unreachable' | 'ca_missing' | 'http_error' | 'bad_payload';

/** Shown in place of a screen whose data the API couldn't give. "Try again" reloads it. */
export default function Offline({ reason, status, message }: { reason: Reason; status: number | null; message: string }) {
    const [retrying, setRetrying] = useState(false);
    const details: Record<Reason, string> = {
        unreachable: 'No answer from the server. It may be down, or this device may be offline.',
        ca_missing: 'The CA bundle set in KOMA_API_CA is not on this device.',
        http_error: `The server answered with HTTP ${status}.`,
        bad_payload: 'The server answered, but not with what this app expected.',
    };

    return (
        <AppShell>
            <Head title="Offline" />

            <section className="notice k-card" aria-labelledby="offline-title" aria-live="polite">
                <span className="notice__icon">
                    <Icon name="wifiOff" size={22} />
                </span>
                <h1 id="offline-title" className="notice__title">
                    Can't load this
                </h1>
                <p className="notice__text">{message}</p>
                <p className="notice__detail">{details[reason]}</p>
                <Button
                    variant="primary"
                    className="k-button--block"
                    onClick={() =>
                        router.reload({ onStart: () => setRetrying(true), onFinish: () => setRetrying(false) })
                    }
                    disabled={retrying}
                >
                    {retrying ? 'Trying…' : 'Try again'}
                </Button>
            </section>
        </AppShell>
    );
}
