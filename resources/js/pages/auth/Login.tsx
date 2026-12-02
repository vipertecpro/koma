import { Form, Head, Link } from '@inertiajs/react';
import { Button, TextField } from '@koma/ui';

import AuthLayout from '@/layouts/AuthLayout';

export default function Login() {
    return (
        <AuthLayout title="Log in" lettering="Okaeri! Welcome back.">
            <Head title="Log in" />
            <Form action="/login" method="post" resetOnError={['password']} className="grid gap-4">
                {({ errors, processing }) => (
                    <>
                        <TextField
                            label="Email"
                            name="email"
                            type="email"
                            autoComplete="username"
                            required
                            autoFocus
                            error={errors.email}
                        />
                        <TextField
                            label="Password"
                            name="password"
                            type="password"
                            autoComplete="current-password"
                            required
                            error={errors.password}
                        />
                        <div className="flex flex-wrap items-center justify-between gap-2">
                            <label className="k-check">
                                <input type="checkbox" name="remember" value="true" /> Keep me logged in
                            </label>
                            <Link href="/forgot" className="text-sm">
                                Forgot your password?
                            </Link>
                        </div>
                        <Button type="submit" variant="spot" disabled={processing}>
                            {processing ? 'Logging in…' : 'Log in'}
                        </Button>
                        <p className="text-sm text-pencil">
                            New here? <Link href="/join">Join Koma</Link>
                        </p>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
