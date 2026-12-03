import { Form, Head, Link } from '@inertiajs/react';
import { Avatar, Button, Card, Icon, buttonClass } from '@koma/ui';

import VerifiedBadge from '@/components/VerifiedBadge';
import DeskLayout, { DeskEmpty, DeskTableFooter, StandingChip } from '@/layouts/DeskLayout';

interface Row {
    id: number;
    name: string;
    handle: string;
    email: string;
    avatar_url: string | null;
    standing: 'active' | 'suspended' | 'banned';
    verified: boolean;
    joined: string;
    followers_count: number;
}

interface Filters {
    q: string;
    standing: string;
    staff: boolean;
    verified: boolean;
}

const toggle =
    'inline-flex h-9 cursor-pointer items-center gap-2 rounded-sm border border-line-strong bg-bg-raised px-3 text-sm text-muted transition-colors hover:text-fg has-[:checked]:border-[color-mix(in_oklab,var(--k-text)_26%,transparent)] has-[:checked]:text-fg';

export default function Index({ people, next, filters }: { people: Row[]; next: string | null; filters: Filters }) {
    const nextUrl = () => {
        const params = new URLSearchParams({ q: filters.q, standing: filters.standing });
        if (filters.staff) params.set('staff', 'true');
        if (filters.verified) params.set('verified', 'true');
        if (next) params.set('before', next);
        return `/desk/people?${params}`;
    };

    return (
        <DeskLayout title="People" description="Everyone with a Koma account, newest first.">
            <Head title="People · The Desk" />
            <Form action="/desk/people" method="get" className="mb-4 flex flex-wrap items-center gap-2">
                <div className="w-full sm:w-auto sm:min-w-72 sm:flex-1 lg:max-w-sm">
                    <label className="sr-only" htmlFor="q">
                        Name, handle or exact email
                    </label>
                    <input
                        id="q"
                        name="q"
                        defaultValue={filters.q}
                        placeholder="Name, handle or exact email"
                        className="k-input k-input--search h-9 text-sm"
                        type="search"
                    />
                </div>
                <select
                    name="standing"
                    defaultValue={filters.standing}
                    className="k-select h-9 w-auto text-sm"
                    aria-label="Standing"
                >
                    <option value="">Anyone</option>
                    <option value="active">Active</option>
                    <option value="suspended">Suspended</option>
                    <option value="banned">Banned</option>
                </select>
                <label className={toggle}>
                    <input
                        type="checkbox"
                        name="staff"
                        value="true"
                        defaultChecked={filters.staff}
                        className="k-check"
                    />{' '}
                    Staff
                </label>
                <label className={toggle}>
                    <input
                        type="checkbox"
                        name="verified"
                        value="true"
                        defaultChecked={filters.verified}
                        className="k-check"
                    />{' '}
                    Verified
                </label>
                <Button type="submit">Search</Button>
            </Form>

            <Card padded={false} className="overflow-hidden">
                <div className="overflow-x-auto">
                    <table className="k-table min-w-[720px] [&_td]:py-2.5">
                        <thead>
                            <tr>
                                <th>Person</th>
                                <th>Email</th>
                                <th>Standing</th>
                                <th className="text-right">Followers</th>
                                <th>Joined</th>
                            </tr>
                        </thead>
                        <tbody>
                            {people.map((person) => (
                                <tr key={person.id}>
                                    <td>
                                        <Link
                                            href={`/desk/people/${person.id}`}
                                            className="group flex items-center gap-2.5 rounded-xs no-underline"
                                        >
                                            <Avatar src={person.avatar_url} name={person.name} size={28} />
                                            <span className="min-w-0">
                                                <span className="flex items-center gap-1 font-medium text-fg group-hover:text-accent">
                                                    {person.name} {person.verified ? <VerifiedBadge size={14} /> : null}
                                                </span>
                                                <span className="block font-mono text-xs text-subtle">
                                                    @{person.handle} · #{person.id}
                                                </span>
                                            </span>
                                        </Link>
                                    </td>
                                    <td className="text-muted">{person.email}</td>
                                    <td>
                                        <StandingChip standing={person.standing} />
                                    </td>
                                    <td className="k-num">{person.followers_count}</td>
                                    <td className="whitespace-nowrap text-muted">{person.joined}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
                {people.length === 0 ? (
                    <DeskEmpty title="Nobody matches">Try a shorter search, or clear the filters.</DeskEmpty>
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
                        <span className="k-num">{people.length}</span> {people.length === 1 ? 'person' : 'people'} shown
                    </DeskTableFooter>
                )}
            </Card>
        </DeskLayout>
    );
}
