import { Head, router } from '@inertiajs/react';
import { Button, Hanko, Icon, Wordmark } from '@koma/ui';
import { useEffect, useState } from 'react';

import { BIOMETRIC_DONE, askBiometric, useNativeEvent } from '../native';

/** Koma is locked: the phone asks for the face or fingerprint (or the passcode), then carries on. */
export default function Locked() {
    const [state, setState] = useState<'asking' | 'idle' | 'failed'>('asking');

    useNativeEvent<{ success: boolean }>(BIOMETRIC_DONE, ({ success }) => {
        if (success) {
            router.post('/unlock');
        } else {
            setState('failed');
        }
    });

    function ask() {
        setState('asking');
        askBiometric('unlock').catch(() => setState('failed'));
    }

    useEffect(() => {
        ask();
    }, []);

    return (
        <main className="locked">
            <Head title="Locked" />
            <Wordmark size={22} />
            <Hanko glyph="鍵" size={84} />
            <h1 className="locked__title">Koma is locked</h1>
            <p className="quiet">Unlock with your face, fingerprint or passcode.</p>
            <Button variant="primary" className="k-button--block" onClick={ask} disabled={state === 'asking'}>
                <Icon name="fingerprint" size={18} />
                {state === 'asking' ? 'Waiting for your phone…' : 'Unlock'}
            </Button>
            {state === 'failed' ? (
                <p className="k-hint" role="alert">
                    That didn’t match. Try again.
                </p>
            ) : null}
        </main>
    );
}
