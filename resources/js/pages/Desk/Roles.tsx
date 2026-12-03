import { Form, Head, Link, router } from '@inertiajs/react';
import { Button, Card, Icon, TextField } from '@koma/ui';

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
        <DeskLayout title="Roles" description="Each role grants its members a set of permissions on the Desk.">
            <Head title="Roles · The Desk" />
            <div className="grid gap-6">
                {roles.map((role) => {
                    const editable = can_manage && role.slug !== 'owner';

                    return (
                        <Card
                            key={role.id}
                            padded={false}
                            className="overflow-hidden"
                            aria-labelledby={`role-${role.id}`}
                        >
                            <header className="flex flex-wrap items-start justify-between gap-3 border-b border-line px-4 py-4 sm:px-6">
                                <div className="min-w-0">
                                    <h2
                                        id={`role-${role.id}`}
                                        className="m-0 flex items-center gap-2 text-base font-semibold tracking-tight"
                                    >
                                        {role.name}
                                        {role.slug === 'owner' ? (
                                            <span className="k-badge">
                                                <Icon name="lock" size={11} className="mr-1" />
                                                Fixed
                                            </span>
                                        ) : null}
                                    </h2>
                                    <p className="mt-1 mb-0 text-sm text-muted">{role.description}</p>
                                </div>
                                <span className="k-chip shrink-0">
                                    <Icon name="users" size={14} />
                                    <span className="k-num text-fg">{role.member_count}</span>
                                    {role.member_count === 1 ? 'member' : 'members'}
                                </span>
                            </header>

                            <Form action={`/desk/roles/${role.id}`} method="put" options={{ preserveScroll: true }}>
                                {({ processing }) => (
                                    <>
                                        <div className="px-4 py-4 sm:px-6">
                                            <p id={`role-${role.id}-permissions`} className="k-eyebrow m-0 mb-2">
                                                Permissions
                                            </p>
                                            <div
                                                role="group"
                                                aria-labelledby={`role-${role.id}-permissions`}
                                                className="grid gap-x-6 gap-y-0.5 sm:grid-cols-2"
                                            >
                                                {catalogue.map((permission) => (
                                                    <label
                                                        key={permission.name}
                                                        className="-mx-2 flex min-h-9 cursor-pointer items-center gap-2.5 rounded-sm px-2 text-sm text-fg transition-colors hover:bg-surface-2 has-[:disabled]:cursor-default has-[:disabled]:text-muted has-[:disabled]:hover:bg-transparent"
                                                    >
                                                        <input
                                                            type="checkbox"
                                                            name="permissions[]"
                                                            value={permission.name}
                                                            defaultChecked={role.permissions.includes(permission.name)}
                                                            disabled={!can_manage || role.slug === 'owner'}
                                                            className="k-check"
                                                        />
                                                        {permission.label}
                                                    </label>
                                                ))}
                                            </div>
                                        </div>
                                        {editable ? (
                                            <div className="flex justify-end border-t border-line bg-bg-raised px-4 py-3 sm:px-6">
                                                <Button type="submit" size="sm" disabled={processing}>
                                                    Save {role.name}
                                                </Button>
                                            </div>
                                        ) : null}
                                    </>
                                )}
                            </Form>

                            <div className="border-t border-line px-4 py-4 sm:px-6">
                                <h3 className="k-eyebrow m-0">Members</h3>
                                {role.members.length ? (
                                    <ul className="m-0 mt-3 flex list-none flex-wrap gap-1.5 p-0">
                                        {role.members.map((member) => (
                                            <li key={member.id} className={can_manage ? 'k-chip pr-1' : 'k-chip'}>
                                                <Link
                                                    href={`/desk/people/${member.id}`}
                                                    className="rounded-xs text-fg no-underline hover:text-accent"
                                                >
                                                    @{member.handle}
                                                </Link>
                                                {can_manage ? (
                                                    <button
                                                        type="button"
                                                        aria-label={`Remove @${member.handle} from ${role.name}`}
                                                        className="grid size-5 cursor-pointer place-items-center rounded-full text-subtle transition-colors hover:bg-surface-3 hover:text-fg"
                                                        onClick={() =>
                                                            router.delete(
                                                                `/desk/roles/${role.id}/members/${member.id}`,
                                                                {
                                                                    preserveScroll: true,
                                                                },
                                                            )
                                                        }
                                                    >
                                                        <Icon name="x" size={12} strokeWidth={2} />
                                                    </button>
                                                ) : null}
                                            </li>
                                        ))}
                                    </ul>
                                ) : (
                                    <p className="mt-2 mb-0 text-sm text-subtle">No members yet.</p>
                                )}
                                {can_manage ? (
                                    <Form
                                        action={`/desk/roles/${role.id}/members`}
                                        method="post"
                                        resetOnSuccess
                                        options={{ preserveScroll: true }}
                                        className="mt-4 flex flex-wrap items-end gap-2"
                                    >
                                        {({ errors, processing }) => (
                                            <>
                                                <div className="min-w-56 flex-1 sm:max-w-80">
                                                    <TextField
                                                        label={`Add someone to ${role.name}`}
                                                        name="handle"
                                                        placeholder="@handle"
                                                        required
                                                        error={errors.handle}
                                                    />
                                                </div>
                                                <Button type="submit" disabled={processing} className="h-10">
                                                    Add
                                                </Button>
                                            </>
                                        )}
                                    </Form>
                                ) : null}
                            </div>
                        </Card>
                    );
                })}
            </div>
        </DeskLayout>
    );
}
