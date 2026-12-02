import { Form, Head } from '@inertiajs/react';
import { Button, TextField } from '@koma/ui';
import { useState } from 'react';

import AuthLayout from '@/layouts/AuthLayout';

export default function TwoStep() {
    const [recovery, setRecovery] = useState(false);

    return (
        <AuthLayout
            title="Two-step check"
            subtitle={
                recovery
                    ? 'Enter one of the recovery codes you saved when you turned two-step sign-in on. Each one works once.'
                    : 'Open your authenticator app and enter the six-digit code for Koma.'
            }
        >
            <Head title="Two-step check" />
            <Form action="/login/two-step" method="post" className="grid gap-4">
                {({ errors, processing }) => (
                    <>
                        {recovery ? (
                            <TextField
                                label="Recovery code"
                                name="recovery_code"
                                autoComplete="one-time-code"
                                required
                                autoFocus
                                className="font-mono"
                                error={errors.code}
                            />
                        ) : (
                            <TextField
                                label="Code"
                                name="code"
                                inputMode="numeric"
                                autoComplete="one-time-code"
                                pattern="[0-9 ]*"
                                maxLength={7}
                                required
                                autoFocus
                                className="k-code-input h-12"
                                error={errors.code}
                            />
                        )}
                        <Button type="submit" variant="primary" disabled={processing} className="mt-2 h-10 w-full">
                            Continue
                        </Button>
                        <button
                            type="button"
                            className="justify-self-center rounded-xs text-sm text-muted underline-offset-4 transition-colors hover:text-fg hover:underline"
                            onClick={() => setRecovery(!recovery)}
                        >
                            {recovery ? 'Use my authenticator app instead' : 'Lost your phone? Use a recovery code'}
                        </button>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
