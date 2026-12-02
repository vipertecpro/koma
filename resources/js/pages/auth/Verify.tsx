import { Form, Head, router } from '@inertiajs/react';
import { Button, TextField } from '@koma/ui';

import AuthLayout from '@/layouts/AuthLayout';

export default function Verify({ email }: { email: string }) {
    return (
        <AuthLayout title="Check your email" lettering="Doki doki… did it arrive?">
            <Head title="Verify your email" />
            <p className="mb-5 text-pencil">
                We sent a six-digit code to <b className="text-text">{email}</b>. It works for 15 minutes.
            </p>
            <Form action="/verify" method="post" resetOnError className="grid gap-4">
                {({ errors, processing }) => (
                    <>
                        <TextField
                            label="Code"
                            name="code"
                            inputMode="numeric"
                            autoComplete="one-time-code"
                            maxLength={7}
                            required
                            autoFocus
                            className="k-input k-code-input"
                            error={errors.code}
                        />
                        <Button type="submit" variant="spot" disabled={processing}>
                            Confirm my email
                        </Button>
                    </>
                )}
            </Form>
            <div className="mt-6 flex flex-wrap gap-3 text-sm">
                <button type="button" className="text-spot underline" onClick={() => router.post('/verify/resend')}>
                    Send a new code
                </button>
                <span className="text-pencil">·</span>
                <button type="button" className="text-pencil underline" onClick={() => router.post('/logout')}>
                    Log out
                </button>
            </div>
            <p className="mt-6 text-sm text-pencil">
                Running Koma locally? The email is in Mailpit at <a href="http://127.0.0.1:8025">127.0.0.1:8025</a>.
            </p>
        </AuthLayout>
    );
}
