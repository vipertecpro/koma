import { Form, Head, Link } from '@inertiajs/react';
import { Button, Card, Icon, buttonClass } from '@koma/ui';

import DeskLayout, { DeskEmpty, DeskTableFooter } from '@/layouts/DeskLayout';

interface Row {
    id: number;
    slug: string;
    name: string;
    private: boolean;
    members_count: number;
    suspended: boolean;
    owner: string | null;
    created: string;
}

interface Filters {
    q: string;
    state: '' | 'suspended';
}

/** A16: every club, newest first, for staff to review. Private clubs are listed like any other. */
export default function Index({ clubs, next, filters }: { clubs: Row[]; next: number | null; filters: Filters }) {
    const tab = (state: Filters['state']) =>
        `/desk/clubs?${new URLSearchParams({ ...(state ? { state } : {}), ...(filters.q ? { q: filters.q } : {}) })}`;
    const nextUrl = () =>
        `/desk/clubs?${new URLSearchParams({ q: filters.q, state: filters.state, before: String(next) })}`;

    return (
        <DeskLayout
            title="Clubs"
            description="Fan clubs, newest first. Suspending one hides it from everyone but staff."
        >
            <Head title="Clubs · The Desk" />
            <div className="mb-4 flex flex-wrap items-center gap-3">
                <nav className="k-tabs" aria-label="Which clubs">
                    <Link href={tab('')} className="k-tab" aria-current={filters.state === '' ? 'page' : undefined}>
                        All
                    </Link>
                    <Link
                        href={tab('suspended')}
                        className="k-tab"
                        aria-current={filters.state === 'suspended' ? 'page' : undefined}
                    >
                        Suspended
                    </Link>
                </nav>
                <Form action="/desk/clubs" method="get" className="ml-auto flex w-full gap-2 sm:w-auto">
                    {filters.state ? <input type="hidden" name="state" value={filters.state} /> : null}
                    <label className="sr-only" htmlFor="q">
                        Club name or address
                    </label>
                    <input
                        id="q"
                        name="q"
                        defaultValue={filters.q}
                        placeholder="Name or address"
                        className="k-input k-input--search h-9 text-sm sm:w-56"
                        type="search"
                    />
                    <Button type="submit" size="sm">
                        Search
                    </Button>
                </Form>
            </div>

            <Card padded={false} className="overflow-hidden">
                <div className="overflow-x-auto">
                    <table className="k-table min-w-[640px] [&_td]:py-2.5">
                        <thead>
                            <tr>
                                <th>Club</th>
                                <th>Owner</th>
                                <th>State</th>
                                <th className="text-right">Members</th>
                                <th>Started</th>
                            </tr>
                        </thead>
                        <tbody>
                            {clubs.map((club) => (
                                <tr key={club.id}>
                                    <td>
                                        <Link
                                            href={`/desk/clubs/${club.id}`}
                                            className="group grid rounded-xs no-underline"
                                        >
                                            <span className="font-medium text-fg group-hover:text-accent">
                                                {club.name}
                                            </span>
                                            <span className="font-mono text-xs text-subtle">
                                                /clubs/{club.slug} · #{club.id}
                                            </span>
                                        </Link>
                                    </td>
                                    <td className="text-muted">{club.owner ? `@${club.owner}` : '—'}</td>
                                    <td>
                                        <span className="flex flex-wrap gap-1.5">
                                            {club.private ? (
                                                <span className="k-chip">
                                                    <Icon name="lock" size={12} />
                                                    Private
                                                </span>
                                            ) : (
                                                <span className="k-chip">Public</span>
                                            )}
                                            {club.suspended ? (
                                                <span className="k-chip k-chip--danger">Suspended</span>
                                            ) : null}
                                        </span>
                                    </td>
                                    <td className="k-num">{club.members_count}</td>
                                    <td className="whitespace-nowrap text-muted">{club.created}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
                {clubs.length === 0 ? (
                    <DeskEmpty title={filters.state ? 'Nothing suspended' : 'No clubs'}>
                        {filters.q ? 'Try a shorter search.' : 'Clubs show up here as fans start them.'}
                    </DeskEmpty>
                ) : (
                    <DeskTableFooter
                        action={
                            next ? (
                                <Link href={nextUrl()} className={buttonClass('secondary', '', 'sm')}>
                                    Older
                                    <Icon name="chevronRight" size={14} />
                                </Link>
                            ) : null
                        }
                    >
                        <span className="k-num">{clubs.length}</span> {clubs.length === 1 ? 'club' : 'clubs'} shown
                    </DeskTableFooter>
                )}
            </Card>
        </DeskLayout>
    );
}
