import { Form, Head, Link } from '@inertiajs/react';
import { Avatar, Button, buttonClass } from '@koma/ui';

import VerifiedBadge from '@/components/VerifiedBadge';
import DeskLayout from '@/layouts/DeskLayout';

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

const standingClass = { active: 'text-ok', suspended: 'text-warn', banned: 'text-alert' } as const;

export default function Index({ people, next, filters }: { people: Row[]; next: string | null; filters: Filters }) {
    const nextUrl = () => {
        const params = new URLSearchParams({ q: filters.q, standing: filters.standing });
        if (filters.staff) params.set('staff', 'true');
        if (filters.verified) params.set('verified', 'true');
        if (next) params.set('before', next);
        return `/desk/people?${params}`;
    };

    return (
        <DeskLayout title="People">
            <Head title="People · The Desk" />
            <Form action="/desk/people" method="get" className="mb-5 flex flex-wrap items-end gap-3">
                <div className="min-w-64 flex-1">
                    <label className="k-label" htmlFor="q">
                        Name, handle or exact email
                    </label>
                    <input id="q" name="q" defaultValue={filters.q} className="k-input" type="search" />
                </div>
                <select
                    name="standing"
                    defaultValue={filters.standing}
                    className="k-select w-auto"
                    aria-label="Standing"
                >
                    <option value="">Anyone</option>
                    <option value="active">Active</option>
                    <option value="suspended">Suspended</option>
                    <option value="banned">Banned</option>
                </select>
                <label className="k-check">
                    <input type="checkbox" name="staff" value="true" defaultChecked={filters.staff} /> Staff
                </label>
                <label className="k-check">
                    <input type="checkbox" name="verified" value="true" defaultChecked={filters.verified} /> Verified
                </label>
                <Button type="submit">Search</Button>
            </Form>

            <div className="k-panel overflow-x-auto">
                <table className="w-full min-w-[720px] text-sm">
                    <thead className="bg-raised text-left text-xs tracking-wider text-pencil uppercase">
                        <tr>
                            <th className="px-3 py-2">Person</th>
                            <th className="px-3 py-2">Email</th>
                            <th className="px-3 py-2">Standing</th>
                            <th className="px-3 py-2 text-right">Followers</th>
                            <th className="px-3 py-2">Joined</th>
                        </tr>
                    </thead>
                    <tbody>
                        {people.map((person) => (
                            <tr key={person.id} className="border-t-2 border-raised">
                                <td className="px-3 py-2">
                                    <Link
                                        href={`/desk/people/${person.id}`}
                                        className="flex items-center gap-2 no-underline"
                                    >
                                        <Avatar src={person.avatar_url} name={person.name} size={28} />
                                        <span className="text-text">
                                            {person.name} {person.verified ? <VerifiedBadge size={14} /> : null}
                                            <span className="block font-dot text-xs text-pencil">
                                                @{person.handle} · #{person.id}
                                            </span>
                                        </span>
                                    </Link>
                                </td>
                                <td className="px-3 py-2 text-pencil">{person.email}</td>
                                <td className={`px-3 py-2 font-bold uppercase ${standingClass[person.standing]}`}>
                                    {person.standing}
                                </td>
                                <td className="px-3 py-2 text-right font-dot tabular-nums">{person.followers_count}</td>
                                <td className="px-3 py-2 font-dot text-pencil">{person.joined}</td>
                            </tr>
                        ))}
                    </tbody>
                </table>
                {people.length === 0 ? <p className="p-6 font-hand text-lg text-pencil">Nobody matches.</p> : null}
            </div>
            {next ? (
                <Link href={nextUrl()} className={buttonClass('default', 'mt-4')}>
                    Older
                </Link>
            ) : null}
        </DeskLayout>
    );
}
