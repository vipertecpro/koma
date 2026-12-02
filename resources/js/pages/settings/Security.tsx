import { Form, Head, router } from '@inertiajs/react';
import { Button, Panel, TextField } from '@koma/ui';

import SettingsLayout from '@/layouts/SettingsLayout';

interface BrowserSession {
    ip_address: string | null;
    user_agent: string | null;
    last_active: string;
    current: boolean;
}

interface Device {
    id: number;
    name: string;
    last_used: string | null;
}

interface Props {
    two_factor: boolean;
    setup: { secret: string; qr_svg: string } | null;
    recovery_codes: string[] | null;
    sessions: BrowserSession[];
    devices: Device[];
}

export default function Security({ two_factor, setup, recovery_codes, sessions, devices }: Props) {
    return (
        <SettingsLayout>
            <Head title="Security" />
            <div className="grid gap-8">
                <Panel className="p-5">
                    <h2 className="mb-1 font-display text-2xl">Two-step sign-in</h2>
                    <p className="mb-4 text-sm text-pencil">
                        {two_factor
                            ? 'On. Logging in asks for a code from your authenticator app.'
                            : 'Off. Turn it on so a stolen password alone can’t get into your account.'}
                    </p>

                    {recovery_codes ? <RecoveryCodes codes={recovery_codes} /> : null}

                    {!two_factor && !setup ? (
                        <PasswordAction action="/settings/two-factor" method="post" label="Turn on" />
                    ) : null}

                    {setup ? (
                        <div className="grid gap-4 sm:grid-cols-[220px_1fr]">
                            <div
                                className="k-panel bg-white p-2"
                                dangerouslySetInnerHTML={{ __html: setup.qr_svg }}
                                aria-label="QR code for your authenticator app"
                                role="img"
                            />
                            <div className="grid content-start gap-3">
                                <p className="text-sm">Scan this with your authenticator app, or type the key:</p>
                                <code className="font-dot text-sm break-all">{setup.secret}</code>
                                <Form
                                    action="/settings/two-factor/confirm"
                                    method="post"
                                    resetOnError
                                    className="grid gap-3"
                                >
                                    {({ errors, processing }) => (
                                        <>
                                            <TextField
                                                label="Code from the app"
                                                name="code"
                                                inputMode="numeric"
                                                autoComplete="one-time-code"
                                                maxLength={7}
                                                required
                                                error={errors.code}
                                            />
                                            <Button type="submit" variant="spot" disabled={processing}>
                                                Confirm and turn on
                                            </Button>
                                        </>
                                    )}
                                </Form>
                            </div>
                        </div>
                    ) : null}

                    {two_factor ? (
                        <div className="flex flex-wrap gap-3">
                            <PasswordAction
                                action="/settings/recovery-codes"
                                method="post"
                                label="New recovery codes"
                            />
                            <PasswordAction action="/settings/two-factor" method="delete" label="Turn off" />
                        </div>
                    ) : null}
                </Panel>

                <Panel className="p-5">
                    <h2 className="mb-1 font-display text-2xl">Browsers</h2>
                    <p className="mb-4 text-sm text-pencil">Where you're logged in on the web.</p>
                    <ul className="mb-4 grid gap-2">
                        {sessions.map((session, index) => (
                            <li
                                key={index}
                                className="flex flex-wrap justify-between gap-2 border-b-2 border-raised pb-2 text-sm"
                            >
                                <span className="min-w-0 truncate">{session.user_agent ?? 'Unknown browser'}</span>
                                <span className="font-dot text-pencil">
                                    {session.ip_address ?? '—'} ·{' '}
                                    {session.current ? 'THIS BROWSER' : session.last_active}
                                </span>
                            </li>
                        ))}
                    </ul>
                    <PasswordAction action="/settings/other-sessions" method="delete" label="Log out other browsers" />
                </Panel>

                <Panel className="p-5">
                    <h2 className="mb-1 font-display text-2xl">Mobile devices</h2>
                    <p className="mb-4 text-sm text-pencil">Phones signed in to the Koma app.</p>
                    {devices.length === 0 ? <p className="font-hand text-lg text-pencil">No devices yet.</p> : null}
                    <ul className="grid gap-2">
                        {devices.map((device) => (
                            <li
                                key={device.id}
                                className="flex items-center justify-between gap-2 border-b-2 border-raised pb-2 text-sm"
                            >
                                <span>
                                    {device.name}{' '}
                                    <span className="text-pencil">
                                        · {device.last_used ? `last used ${device.last_used}` : 'never used'}
                                    </span>
                                </span>
                                <Button
                                    onClick={() =>
                                        router.delete(`/settings/devices/${device.id}`, { preserveScroll: true })
                                    }
                                >
                                    Sign out
                                </Button>
                            </li>
                        ))}
                    </ul>
                </Panel>
            </div>
        </SettingsLayout>
    );
}

function RecoveryCodes({ codes }: { codes: string[] }) {
    return (
        <div className="k-panel k-tone-light mb-4 p-4">
            <p className="mb-2 font-bold">
                Save these recovery codes somewhere safe. Each works once, and they won't be shown again.
            </p>
            <ul className="grid grid-cols-2 gap-1 font-dot">
                {codes.map((code) => (
                    <li key={code}>{code}</li>
                ))}
            </ul>
        </div>
    );
}

/** A small form that asks for the current password before a sensitive change. */
function PasswordAction({ action, method, label }: { action: string; method: 'post' | 'delete'; label: string }) {
    return (
        <Form
            action={action}
            method={method}
            resetOnSuccess
            resetOnError
            options={{ preserveScroll: true }}
            className="flex flex-wrap items-end gap-2"
        >
            {({ errors, processing }) => (
                <>
                    <div className="min-w-56 flex-1">
                        <TextField
                            label="Current password"
                            name="password"
                            type="password"
                            autoComplete="current-password"
                            required
                            error={errors.password}
                        />
                    </div>
                    <Button type="submit" disabled={processing}>
                        {label}
                    </Button>
                </>
            )}
        </Form>
    );
}
