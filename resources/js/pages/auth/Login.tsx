import { Form, Head, Link } from '@inertiajs/react';
import { Button, TextField } from '@koma/ui';

import AuthLayout from '@/layouts/AuthLayout';

export default function Login() {
    return (
        <AuthLayout
            title="Log in"
            subtitle="Welcome back. Pick up where you left off."
            footer={
                <>
                    New here?{' '}
                    <Link href="/join" className="k-link font-medium">
                        Join Koma
                    </Link>
                </>
            }
        >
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
                        <div className="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
                            <label className="flex cursor-pointer items-center gap-2 text-sm text-muted">
                                <input type="checkbox" name="remember" value="true" className="k-check" /> Keep me
                                logged in
                            </label>
                            <Link href="/forgot" className="k-link text-sm text-muted hover:text-fg">
                                Forgot your password?
                            </Link>
                        </div>
                        <Button type="submit" variant="primary" disabled={processing} className="mt-2 h-10 w-full">
                            {processing ? 'Logging in…' : 'Log in'}
                        </Button>
                    </>
                )}
            </Form>
        </AuthLayout>
    );
}
