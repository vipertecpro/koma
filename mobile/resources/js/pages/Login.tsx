import { Head, useForm, usePage } from '@inertiajs/react';
import { Backdrop, Button, Kanji, TextField, Wordmark } from '@koma/ui';
import type { FormEvent } from 'react';
import { useState } from 'react';

import type { SharedProps } from '../types';

/**
 * Email and password, then, for accounts with two-step sign-in, the authenticator code. The
 * code field appears when the API answers with a "code" error, and the password stays filled
 * so the second submit sends all three.
 */
export default function Login({ server }: { server: string }) {
    const { status } = usePage<SharedProps>().props;
    const form = useForm({ email: '', password: '', code: '' });
    const [askForCode, setAskForCode] = useState(false);
    const [sentCode, setSentCode] = useState(false);

    function submit(event: FormEvent) {
        event.preventDefault();
        const withCode = askForCode && form.data.code.trim() !== '';

        form.post('/login', {
            onError: (errors) => {
                setSentCode(withCode);

                if (errors.code) {
                    setAskForCode(true);
                    form.reset('code');
                } else {
                    setAskForCode(false);
                    form.reset('password', 'code');
                }
            },
        });
    }

    return (
        <div className="auth">
            <Head title="Sign in" />
            <Backdrop>
                <Kanji className="auth__kanji">おかえり</Kanji>
            </Backdrop>

            <div className="auth__inner">
                <Wordmark size={24} />

                <header className="auth__head">
                    <h1 className="page-title">Sign in</h1>
                    <p className="lede">Welcome back. Pick up where you left off.</p>
                </header>

                {status ? (
                    <div role="status" className="k-toast auth__toast">
                        {status}
                    </div>
                ) : null}

                <form onSubmit={submit} className="auth__form" noValidate>
                    <TextField
                        label="Email"
                        name="email"
                        type="email"
                        inputMode="email"
                        autoComplete="username"
                        autoCapitalize="none"
                        required
                        value={form.data.email}
                        onChange={(event) => form.setData('email', event.target.value)}
                        error={form.errors.email}
                    />
                    <TextField
                        label="Password"
                        name="password"
                        type="password"
                        autoComplete="current-password"
                        required
                        value={form.data.password}
                        onChange={(event) => form.setData('password', event.target.value)}
                        error={form.errors.password}
                    />
                    {askForCode ? (
                        <TextField
                            label="Authenticator code"
                            name="code"
                            inputMode="numeric"
                            autoComplete="one-time-code"
                            pattern="[0-9 ]*"
                            maxLength={7}
                            required
                            autoFocus
                            className="k-code-input"
                            value={form.data.code}
                            onChange={(event) => form.setData('code', event.target.value)}
                            hint="Two-step sign-in is on for this account. Enter the six-digit code from your authenticator app."
                            error={sentCode ? form.errors.code : undefined}
                        />
                    ) : null}
                    <Button type="submit" variant="primary" size="lg" className="k-button--block" disabled={form.processing}>
                        {form.processing ? 'Signing in…' : 'Sign in'}
                    </Button>
                </form>

                <p className="auth__note">
                    New to Koma? Join on the web first, then sign in here.
                    <span className="auth__server">
                        Server <span className="k-num">{server}</span>
                    </span>
                </p>
            </div>
        </div>
    );
}
