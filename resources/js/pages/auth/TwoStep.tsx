import { Form, Head } from '@inertiajs/react';
import { Button, TextField } from '@koma/ui';
import { useState } from 'react';

import AuthLayout from '@/layouts/AuthLayout';

export default function TwoStep() {
    const [recovery, setRecovery] = useState(false);

    return (
        <AuthLayout title="Two-step check" lettering="One more step…">
            <Head title="Two-step check" />
            <p className="mb-5 text-pencil">
                {recovery
                    ? 'Enter one of the recovery codes you saved when you turned two-step sign-in on. Each one works once.'
                    : 'Open your authenticator app and enter the six-digit code for Koma.'}
            </p>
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
                                className="k-input k-code-input"
                                error={errors.code}
                            />
                        )}
                        <Button type="submit" variant="spot" disabled={processing}>
                            Continue
                        </Button>
                        <button
                            type="button"
                            className="text-left text-sm text-spot underline"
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
