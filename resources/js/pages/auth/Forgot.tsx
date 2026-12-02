import { Form, Head, Link } from '@inertiajs/react';
import { Button, TextField } from '@koma/ui';

import AuthLayout from '@/layouts/AuthLayout';

export default function Forgot() {
    return (
        <AuthLayout title="Reset your password" lettering="It happens to everyone.">
            <Head title="Forgot password" />
            <p className="mb-5 text-pencil">Enter your email and we'll send you a link to choose a new password.</p>
            <Form action="/forgot" method="post" className="grid gap-4">
                {({ errors, processing }) => (
                    <>
                        <TextField
                            label="Email"
                            name="email"
                            type="email"
                            autoComplete="email"
                            required
                            autoFocus
                            error={errors.email}
                        />
                        <Button type="submit" variant="spot" disabled={processing}>
                            Send reset link
                        </Button>
                        <Link href="/login" className="text-sm">
                            Back to log in
                        </Link>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
