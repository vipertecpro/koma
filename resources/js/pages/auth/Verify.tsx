import { Form, Head, router } from '@inertiajs/react';
import { Button, TextField } from '@koma/ui';

import AuthLayout from '@/layouts/AuthLayout';

type Props = {
    email: string;
    /** Where the code goes: `/verify` when signed in, `/join/verify` right after joining. */
    action?: string;
    resend?: string;
    /** Just joined and not signed in yet: offer to start again instead of logging out. */
    joining?: boolean;
};

export default function Verify({ email, action = '/verify', resend = '/verify/resend', joining = false }: Props) {
    return (
        <AuthLayout
            title="Check your email"
            subtitle={
                <>
                    We sent a six-digit code to <span className="font-medium break-all text-fg">{email}</span>. It works
                    for 15 minutes.
                </>
            }
            footer={
                <p className="m-0 text-xs text-subtle">
                    Running Koma locally? The email is in Mailpit at{' '}
                    <a href="http://127.0.0.1:8025" className="k-link font-mono text-muted hover:text-fg">
                        127.0.0.1:8025
                    </a>
                    .
                </p>
            }
        >
            <Head title="Verify your email" />
            <Form action={action} method="post" resetOnError className="grid gap-4">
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
                            className="k-code-input h-12"
                            error={errors.code}
                        />
                        <Button type="submit" variant="primary" disabled={processing} className="mt-2 h-10 w-full">
                            Confirm my email
                        </Button>
                    </>
                )}
            </Form>
            <div className="mt-5 flex items-center justify-center gap-1 border-t border-line pt-5">
                <Button variant="ghost" size="sm" onClick={() => router.post(resend)}>
                    Send a new code
                </Button>
                <span aria-hidden="true" className="text-subtle">
                    ·
                </span>
                {joining ? (
                    <Button variant="ghost" size="sm" onClick={() => router.get('/join')}>
                        Use another address
                    </Button>
                ) : (
                    <Button variant="ghost" size="sm" onClick={() => router.post('/logout')}>
                        Log out
                    </Button>
                )}
            </div>
        </AuthLayout>
    );
}
