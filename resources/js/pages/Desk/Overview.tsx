import { Head, Link } from '@inertiajs/react';
import { Card, Icon } from '@koma/ui';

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
        { label: 'Fans', value: numbers.fans, href: '/desk/people', dot: '' },
        { label: 'Joined in the last day', value: numbers.joined_today, href: '/desk/people', dot: 'bg-airing' },
        { label: 'Verified', value: numbers.verified, href: '/desk/people?verified=true', dot: 'bg-accent' },
        { label: 'Suspended now', value: numbers.suspended, href: '/desk/people?standing=suspended', dot: 'bg-warn' },
        { label: 'Banned', value: numbers.banned, href: '/desk/people?standing=banned', dot: 'bg-danger' },
        { label: 'Staff', value: numbers.staff, href: '/desk/people?staff=true', dot: '' },
    ];

    return (
        <DeskLayout title="Overview" description="Who's on Koma right now, at a glance.">
            <Head title="The Desk" />
            <div className="grid grid-cols-2 gap-3 lg:grid-cols-3 lg:gap-4">
                {tiles.map((tile) => (
                    <Link
                        key={tile.label}
                        href={tile.href}
                        className="k-card group block p-4 no-underline transition-colors hover:border-line-strong hover:bg-surface-2 sm:p-5"
                    >
                        <span className="flex items-center gap-2">
                            {tile.dot ? (
                                <span aria-hidden="true" className={`size-1.5 shrink-0 rounded-full ${tile.dot}`} />
                            ) : null}
                            <span className="k-eyebrow min-w-0 truncate">{tile.label}</span>
                            <Icon
                                name="arrowRight"
                                size={14}
                                className="ml-auto text-subtle opacity-0 transition-opacity group-hover:opacity-100 group-focus-visible:opacity-100"
                            />
                        </span>
                        <span className="k-num mt-3 block text-[28px] leading-none font-medium tracking-tight text-fg sm:text-[32px]">
                            {format(tile.value)}
                        </span>
                    </Link>
                ))}
            </div>

            <Card
                className="mt-6"
                title="Your permissions"
                actions={<span className="k-num text-xs text-subtle">{permissions.length}</span>}
            >
                <ul className="m-0 flex list-none flex-wrap gap-1.5 p-0">
                    {permissions.map((permission) => (
                        <li key={permission}>
                            <code className="k-chip font-mono text-xs">{permission}</code>
                        </li>
                    ))}
                </ul>
                <p className="mt-4 mb-0 text-sm text-muted">
                    Live activity, analytics and system health join this page in milestone 10.
                </p>
            </Card>
        </DeskLayout>
    );
}
