import { Head, Link } from '@inertiajs/react';
import { Panel } from '@koma/ui';

import DeskLayout from '@/layouts/DeskLayout';

interface Numbers {
    fans: number;
    joined_today: number;
    verified: number;
    suspended: number;
    banned: number;
    staff: number;
}

const format = (value: number) => new Intl.NumberFormat('en-US').format(value);

export default function Overview({ numbers, permissions }: { numbers: Numbers; permissions: string[] }) {
    const tiles = [
        { label: 'Fans', value: numbers.fans, href: '/desk/people' },
        { label: 'Joined in the last day', value: numbers.joined_today, href: '/desk/people' },
        { label: 'Verified', value: numbers.verified, href: '/desk/people?verified=true' },
        { label: 'Suspended now', value: numbers.suspended, href: '/desk/people?standing=suspended' },
        { label: 'Banned', value: numbers.banned, href: '/desk/people?standing=banned' },
        { label: 'Staff', value: numbers.staff, href: '/desk/people?staff=true' },
    ];

    return (
        <DeskLayout title="Overview">
            <Head title="The Desk" />
            <div className="grid grid-cols-2 gap-3 lg:grid-cols-3">
                {tiles.map((tile) => (
                    <Link
                        key={tile.label}
                        href={tile.href}
                        className="k-panel block p-4 text-text no-underline hover:bg-marker hover:text-on-marker"
                    >
                        <span className="block text-sm text-pencil">{tile.label}</span>
                        <span className="font-dot text-3xl tabular-nums">{format(tile.value)}</span>
                    </Link>
                ))}
            </div>
            <Panel className="mt-6 p-4 text-sm">
                <p className="mb-2 font-bold">Your permissions</p>
                <div className="flex flex-wrap gap-2">
                    {permissions.map((permission) => (
                        <code key={permission}>{permission}</code>
                    ))}
                </div>
                <p className="mt-3 text-pencil">
                    Live activity, analytics and system health join this page in milestone 10.
                </p>
            </Panel>
        </DeskLayout>
    );
}
