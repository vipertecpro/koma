import { Form, Head, Link } from '@inertiajs/react';
import { Button, TextField } from '@koma/ui';

import SettingsLayout, { SettingsBody, SettingsFooter, SettingsSection } from '@/layouts/SettingsLayout';

export default function Account({ email, pending_email }: { email: string; pending_email: string | null }) {
    return (
        <SettingsLayout>
            <Head title="Account settings" />
            <SettingsSection
                title="Email"
                description="A new address has to be confirmed with a code before it counts."
            >
                {pending_email && (
                    <p className="m-0 px-4 pt-4 text-sm text-muted sm:px-6" role="status">
                        Waiting for the code sent to{' '}
                        <span className="font-medium break-all text-fg">{pending_email}</span>. Until it's entered, your
                        account stays on {email}.{' '}
                        <Link href="/verify" className="k-link">
                            Enter the code
                        </Link>
                    </p>
                )}
                <Form action="/settings/email" method="put" resetOnSuccess={['password']}>
                    {({ errors, processing }) => (
                        <>
                            <SettingsBody className="sm:grid-cols-2">
                                <TextField
                                    label="Email"
                                    name="email"
                                    type="email"
                                    defaultValue={email}
                                    autoComplete="email"
                                    required
                                    error={errors.email}
                                />
                                <TextField
                                    label="Current password"
                                    name="password"
                                    type="password"
                                    autoComplete="current-password"
                                    required
                                    error={errors.password}
                                />
                            </SettingsBody>
                            <SettingsFooter hint="Confirm with your current password.">
                                <Button type="submit" disabled={processing}>
                                    Change email
                                </Button>
                            </SettingsFooter>
                        </>
                    )}
                </Form>
            </SettingsSection>

            <SettingsSection title="Password" description="Changing it signs you out everywhere else.">
                <Form action="/settings/password" method="put" resetOnSuccess resetOnError>
                    {({ errors, processing }) => (
                        <>
                            <SettingsBody>
                                <div className="sm:max-w-[calc(50%-8px)]">
                                    <TextField
                                        label="Current password"
                                        name="current_password"
                                        type="password"
                                        autoComplete="current-password"
                                        required
                                        error={errors.current_password}
                                    />
                                </div>
                                <div className="grid gap-4 sm:grid-cols-2">
                                    <TextField
                                        label="New password"
                                        name="password"
                                        type="password"
                                        autoComplete="new-password"
                                        required
                                        error={errors.password}
                                    />
                                    <TextField
                                        label="New password again"
                                        name="password_confirmation"
                                        type="password"
                                        autoComplete="new-password"
                                        required
                                    />
                                </div>
                            </SettingsBody>
                            <SettingsFooter>
                                <Button type="submit" disabled={processing}>
                                    Change password
                                </Button>
                            </SettingsFooter>
                        </>
                    )}
                </Form>
            </SettingsSection>
        </SettingsLayout>
    );
}
