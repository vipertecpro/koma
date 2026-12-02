import { Form, Head, Link } from '@inertiajs/react';
import { Button, TextField } from '@koma/ui';

import AuthLayout from '@/layouts/AuthLayout';

export default function Join() {
    return (
        <AuthLayout title="Join Koma" lettering="Welcome to the club!">
            <Head title="Join" />
            <Form
                action="/join"
                method="post"
                resetOnError={['password', 'password_confirmation']}
                className="grid gap-4"
            >
                {({ errors, processing }) => (
                    <>
                        <TextField
                            label="Name"
                            name="name"
                            autoComplete="name"
                            required
                            maxLength={60}
                            error={errors.name}
                        />
                        <TextField
                            label="Handle"
                            name="handle"
                            autoComplete="username"
                            required
                            maxLength={30}
                            hint="3 to 30 letters, numbers, dots or underscores. Your page is koma.test/@handle."
                            error={errors.handle}
                        />
                        <TextField
                            label="Email"
                            name="email"
                            type="email"
                            autoComplete="email"
                            required
                            error={errors.email}
                        />
                        <TextField
                            label="Password"
                            name="password"
                            type="password"
                            autoComplete="new-password"
                            required
                            hint="At least 8 characters."
                            error={errors.password}
                        />
                        <TextField
                            label="Password again"
                            name="password_confirmation"
                            type="password"
                            autoComplete="new-password"
                            required
                        />
                        <Button type="submit" variant="spot" disabled={processing} className="mt-2">
                            {processing ? 'Creating your account…' : 'Create account'}
                        </Button>
                        <p className="text-sm text-pencil">
                            Already on Koma? <Link href="/login">Log in</Link>
                        </p>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
