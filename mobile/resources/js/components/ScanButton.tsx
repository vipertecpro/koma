import { router, usePage } from '@inertiajs/react';
import { Button, Icon } from '@koma/ui';
import { useState } from 'react';

import { CODE_SCANNED, openScanner, useNativeEvent } from '../native';
import type { Scanned } from '../native';
import type { SharedProps } from '../types';

const SESSION = 'fan-card';

/** The handle in a fan card's QR code: a profile URL on Koma's own web address, and nothing else. */
export function handleFrom(code: string, komaUrl: string): string | null {
    try {
        const url = new URL(code.trim());
        if (url.origin !== new URL(komaUrl).origin) {
            return null;
        }
        const match = /^\/@([A-Za-z0-9_.]+)(?:\/card)?\/?$/.exec(url.pathname);
        return match ? match[1] : null;
    } catch {
        return null;
    }
}

/**
 * Scans a friend's fan card and opens their profile, ready to follow. Any other code is turned
 * away: the app only follows links to Koma itself. Inside the app only.
 */
export default function ScanButton({ block = false }: { block?: boolean }) {
    const { native, koma_url } = usePage<SharedProps>().props;
    const [problem, setProblem] = useState<string | null>(null);

    useNativeEvent<Scanned>(
        CODE_SCANNED,
        (scanned) => {
            if (scanned.id && scanned.id !== SESSION) {
                return;
            }
            const handle = handleFrom(scanned.data, koma_url);
            if (handle) {
                setProblem(null);
                router.visit(`/@${handle}`);
            } else {
                setProblem('That code isn’t a Koma fan card.');
            }
        },
        native,
    );

    if (!native) {
        return null;
    }

    return (
        <div className="scan">
            <Button
                className={block ? 'k-button--block' : undefined}
                onClick={() => {
                    setProblem(null);
                    openScanner(SESSION, 'Scan a Koma fan card').catch(() =>
                        setProblem('The camera isn’t available. Allow it for Koma in Settings.'),
                    );
                }}
            >
                <Icon name="scan" size={18} />
                Scan a fan card
            </Button>
            {problem ? (
                <p className="k-hint" role="alert">
                    {problem}
                </p>
            ) : null}
        </div>
    );
}
