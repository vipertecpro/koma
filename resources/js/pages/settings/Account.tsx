import { Form, Head } from '@inertiajs/react';
import { Button, Panel, TextField } from '@koma/ui';

import SettingsLayout from '@/layouts/SettingsLayout';

export default function Account({ email }: { email: string }) {
    return (
        <SettingsLayout>
            <Head title="Account settings" />
            <div className="grid gap-8">
                <Panel className="p-5">
                    <h2 className="mb-1 font-display text-2xl">Email</h2>
                    <p className="mb-4 text-sm text-pencil">
                        A new address has to be confirmed with a code before it counts.
                    </p>
                    <Form action="/settings/email" method="put" resetOnSuccess={['password']} className="grid gap-4">
                        {({ errors, processing }) => (
                            <>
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
                                <Button type="submit" disabled={processing}>
                                    Change email
                                </Button>
                            </>
                        )}
                    </Form>
                </Panel>

                <Panel className="p-5">
                    <h2 className="mb-1 font-display text-2xl">Password</h2>
                    <p className="mb-4 text-sm text-pencil">Changing it signs you out everywhere else.</p>
                    <Form action="/settings/password" method="put" resetOnSuccess resetOnError className="grid gap-4">
                        {({ errors, processing }) => (
                            <>
                                <TextField
                                    label="Current password"
                                    name="current_password"
                                    type="password"
                                    autoComplete="current-password"
                                    required
                                    error={errors.current_password}
                                />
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
                                <Button type="submit" disabled={processing}>
                                    Change password
                                </Button>
                            </>
                        )}
                    </Form>
                </Panel>
            </div>
        </SettingsLayout>
    );
}
