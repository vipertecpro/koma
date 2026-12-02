import { Form, Head } from '@inertiajs/react';
import { Button, TextField } from '@koma/ui';

import AuthLayout from '@/layouts/AuthLayout';

export default function Reset({ token, email }: { token: string; email: string }) {
    return (
        <AuthLayout title="Choose a new password" subtitle="Use at least 8 characters.">
            <Head title="Reset password" />
            <Form
                action="/reset"
                method="post"
                resetOnError={['password', 'password_confirmation']}
                className="grid gap-4"
            >
                {({ errors, processing }) => (
                    <>
                        <input type="hidden" name="token" value={token} />
                        <TextField
                            label="Email"
                            name="email"
                            type="email"
                            autoComplete="username"
                            defaultValue={email}
                            readOnly
                            className="text-muted"
                            error={errors.email}
                        />
                        <TextField
                            label="New password"
                            name="password"
                            type="password"
                            autoComplete="new-password"
                            required
                            autoFocus
                            error={errors.password}
                        />
                        <TextField
                            label="New password again"
                            name="password_confirmation"
                            type="password"
                            autoComplete="new-password"
                            required
                        />
                        <Button type="submit" variant="primary" disabled={processing} className="mt-2 h-10 w-full">
                            Save password
                        </Button>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
