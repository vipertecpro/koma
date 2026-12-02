import { Form, Head, Link, router } from '@inertiajs/react';
import { Button, Panel, TextField } from '@koma/ui';

import DeskLayout from '@/layouts/DeskLayout';

interface RoleView {
    id: number;
    slug: string;
    name: string;
    description: string;
    permissions: string[];
    members: { id: number; name: string; handle: string }[];
    member_count: number;
}

export default function Roles({
    roles,
    catalogue,
    can_manage,
}: {
    roles: RoleView[];
    catalogue: { name: string; label: string }[];
    can_manage: boolean;
}) {
    return (
        <DeskLayout title="Roles">
            <Head title="Roles · The Desk" />
            <div className="grid gap-5">
                {roles.map((role) => (
                    <Panel key={role.id} className="p-4">
                        <div className="mb-3 flex flex-wrap items-baseline justify-between gap-2">
                            <h2 className="font-display text-xl">{role.name}</h2>
                            <span className="font-dot text-sm text-pencil">{role.member_count} members</span>
                        </div>
                        <p className="mb-4 text-sm text-pencil">{role.description}</p>

                        <Form
                            action={`/desk/roles/${role.id}`}
                            method="put"
                            options={{ preserveScroll: true }}
                            className="grid gap-3"
                        >
                            {({ processing }) => (
                                <>
                                    <div className="grid gap-1 sm:grid-cols-2">
                                        {catalogue.map((permission) => (
                                            <label key={permission.name} className="k-check min-h-9 text-sm">
                                                <input
                                                    type="checkbox"
                                                    name="permissions[]"
                                                    value={permission.name}
                                                    defaultChecked={role.permissions.includes(permission.name)}
                                                    disabled={!can_manage || role.slug === 'owner'}
                                                />
                                                {permission.label}
                                            </label>
                                        ))}
                                    </div>
                                    {can_manage && role.slug !== 'owner' ? (
                                        <Button type="submit" disabled={processing} className="justify-self-start">
                                            Save {role.name}
                                        </Button>
                                    ) : null}
                                </>
                            )}
                        </Form>

                        <div className="mt-5 border-t-2 border-raised pt-4">
                            <ul className="mb-3 flex flex-wrap gap-2">
                                {role.members.map((member) => (
                                    <li key={member.id} className="k-chip">
                                        <Link href={`/desk/people/${member.id}`}>@{member.handle}</Link>
                                        {can_manage ? (
                                            <button
                                                type="button"
                                                aria-label={`Remove @${member.handle} from ${role.name}`}
                                                onClick={() =>
                                                    router.delete(`/desk/roles/${role.id}/members/${member.id}`, {
                                                        preserveScroll: true,
                                                    })
                                                }
                                            >
                                                ×
                                            </button>
                                        ) : null}
                                    </li>
                                ))}
                            </ul>
                            {can_manage ? (
                                <Form
                                    action={`/desk/roles/${role.id}/members`}
                                    method="post"
                                    resetOnSuccess
                                    options={{ preserveScroll: true }}
                                    className="flex flex-wrap items-end gap-2"
                                >
                                    {({ errors, processing }) => (
                                        <>
                                            <div className="min-w-56 flex-1">
                                                <TextField
                                                    label={`Add someone to ${role.name}`}
                                                    name="handle"
                                                    placeholder="@handle"
                                                    required
                                                    error={errors.handle}
                                                />
                                            </div>
                                            <Button type="submit" disabled={processing}>
                                                Add
                                            </Button>
                                        </>
                                    )}
                                </Form>
                            ) : null}
                        </div>
                    </Panel>
                ))}
            </div>
        </DeskLayout>
    );
}
