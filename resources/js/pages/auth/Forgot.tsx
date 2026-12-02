import { Form, Head, Link } from '@inertiajs/react';
import { Button, TextField } from '@koma/ui';

import AuthLayout from '@/layouts/AuthLayout';

export default function Forgot() {
    return (
        <AuthLayout
            title="Reset your password"
            subtitle="Enter your email and we'll send you a link to choose a new password."
            footer={
                <>
                    Remembered it?{' '}
                    <Link href="/login" className="k-link font-medium">
                        Back to log in
                    </Link>
                </>
            }
        >
            <Head title="Forgot password" />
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
                        <Button type="submit" variant="primary" disabled={processing} className="mt-2 h-10 w-full">
                            Send reset link
                        </Button>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
