import { Form, Head, router } from '@inertiajs/react';
import { Button, Icon, TextField } from '@koma/ui';
import type { ButtonVariant } from '@koma/ui';

import SettingsLayout, { SettingsBody, SettingsSection } from '@/layouts/SettingsLayout';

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

            <SettingsSection
                title="Two-step sign-in"
                description={
                    two_factor
                        ? 'On. Logging in asks for a code from your authenticator app.'
                        : 'Off. Turn it on so a stolen password alone can’t get into your account.'
                }
                aside={
                    two_factor ? (
                        <span className="k-chip k-chip--airing">On</span>
                    ) : (
                        <span className="k-badge">Off</span>
                    )
                }
            >
                <SettingsBody>
                    {recovery_codes ? <RecoveryCodes codes={recovery_codes} /> : null}

                    {!two_factor && !setup ? (
                        <PasswordAction action="/settings/two-factor" method="post" label="Turn on" variant="primary" />
                    ) : null}

                    {setup ? (
                        <div className="grid gap-6 sm:grid-cols-[176px_minmax(0,1fr)]">
                            <div
                                className="w-44 rounded-md border border-line bg-white p-3 [&_svg]:block [&_svg]:h-auto [&_svg]:w-full"
                                dangerouslySetInnerHTML={{ __html: setup.qr_svg }}
                                aria-label="QR code for your authenticator app"
                                role="img"
                            />
                            <div className="grid min-w-0 content-start gap-4">
                                <div className="grid gap-2">
                                    <p className="m-0 text-sm text-muted">
                                        Scan this with your authenticator app, or type the key:
                                    </p>
                                    <code className="rounded-sm border border-line bg-bg-raised px-3 py-2 font-mono text-sm tracking-wide break-all text-fg">
                                        {setup.secret}
                                    </code>
                                </div>
                                <Form
                                    action="/settings/two-factor/confirm"
                                    method="post"
                                    resetOnError
                                    className="flex flex-wrap items-end gap-2"
                                >
                                    {({ errors, processing }) => (
                                        <>
                                            <div className="min-w-48 flex-1">
                                                <TextField
                                                    label="Code from the app"
                                                    name="code"
                                                    inputMode="numeric"
                                                    autoComplete="one-time-code"
                                                    maxLength={7}
                                                    required
                                                    className="font-mono tracking-widest"
                                                    error={errors.code}
                                                />
                                            </div>
                                            <Button
                                                type="submit"
                                                variant="primary"
                                                disabled={processing}
                                                className="h-10"
                                            >
                                                Confirm and turn on
                                            </Button>
                                        </>
                                    )}
                                </Form>
                            </div>
                        </div>
                    ) : null}

                    {two_factor ? (
                        <PasswordAction action="/settings/recovery-codes" method="post" label="New recovery codes" />
                    ) : null}
                </SettingsBody>
            </SettingsSection>

            <SettingsSection title="Browsers" description="Where you're logged in on the web.">
                <ul className="m-0 mt-4 list-none divide-y divide-line border-t border-line p-0">
                    {sessions.map((session, index) => (
                        <li key={index} className="flex items-center gap-3 px-4 py-3 sm:px-6">
                            <span className="min-w-0 flex-1">
                                <span className="block truncate text-sm text-fg">
                                    {session.user_agent ?? 'Unknown browser'}
                                </span>
                                <span className="block truncate font-mono text-xs text-subtle">
                                    {session.ip_address ?? '—'}
                                    {session.current ? null : ` · ${session.last_active}`}
                                </span>
                            </span>
                            {session.current ? (
                                <span className="k-chip k-chip--airing shrink-0">This browser</span>
                            ) : null}
                        </li>
                    ))}
                </ul>
                <div className="border-t border-line bg-bg-raised p-4 sm:px-6">
                    <PasswordAction action="/settings/other-sessions" method="delete" label="Log out other browsers" />
                </div>
            </SettingsSection>

            <SettingsSection title="Mobile devices" description="Phones signed in to the Koma app.">
                {devices.length === 0 ? (
                    <p className="m-0 mt-4 border-t border-line px-4 py-8 text-center text-sm text-muted sm:px-6">
                        No devices yet.
                    </p>
                ) : (
                    <ul className="m-0 mt-4 list-none divide-y divide-line border-t border-line p-0">
                        {devices.map((device) => (
                            <li key={device.id} className="flex items-center gap-3 px-4 py-3 sm:px-6">
                                <span className="min-w-0 flex-1">
                                    <span className="block truncate text-sm text-fg">{device.name}</span>
                                    <span className="block truncate text-xs text-subtle">
                                        {device.last_used ? `Last used ${device.last_used}` : 'Never used'}
                                    </span>
                                </span>
                                <Button
                                    size="sm"
                                    onClick={() =>
                                        router.delete(`/settings/devices/${device.id}`, { preserveScroll: true })
                                    }
                                >
                                    Sign out
                                </Button>
                            </li>
                        ))}
                    </ul>
                )}
            </SettingsSection>

            {two_factor ? (
                <SettingsSection
                    tone="danger"
                    title="Danger zone"
                    description="Turning two-step sign-in off means your password alone gets into your account again."
                >
                    <SettingsBody>
                        <PasswordAction
                            action="/settings/two-factor"
                            method="delete"
                            label="Turn off two-step sign-in"
                            variant="danger"
                        />
                    </SettingsBody>
                </SettingsSection>
            ) : null}
        </SettingsLayout>
    );
}

function RecoveryCodes({ codes }: { codes: string[] }) {
    return (
        <div className="rounded-md border border-[color-mix(in_oklab,var(--k-warn)_30%,transparent)] bg-warn-soft p-4">
            <p className="m-0 flex items-start gap-2 text-sm font-medium text-fg">
                <Icon name="key" size={16} className="mt-0.5 text-warn" />
                Save these recovery codes somewhere safe. Each works once, and they won't be shown again.
            </p>
            <ul className="m-0 mt-3 grid list-none grid-cols-2 gap-x-6 gap-y-1.5 p-0 font-mono text-sm text-fg">
                {codes.map((code) => (
                    <li key={code}>{code}</li>
                ))}
            </ul>
        </div>
    );
}

/** A small form that asks for the current password before a sensitive change. */
function PasswordAction({
    action,
    method,
    label,
    variant = 'secondary',
}: {
    action: string;
    method: 'post' | 'delete';
    label: string;
    variant?: ButtonVariant;
}) {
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
                    <div className="min-w-56 flex-1 sm:max-w-80">
                        <TextField
                            label="Current password"
                            name="password"
                            type="password"
                            autoComplete="current-password"
                            required
                            error={errors.password}
                        />
                    </div>
                    <Button type="submit" variant={variant} disabled={processing} className="h-10">
                        {label}
                    </Button>
                </>
            )}
        </Form>
    );
}
