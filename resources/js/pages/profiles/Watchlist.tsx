import { Head, Link, usePage } from '@inertiajs/react';
import { SeriesCover } from '@koma/ui';

import AppLayout from '@/layouts/AppLayout';
import SiteLayout from '@/layouts/SiteLayout';
import type { Profile, SeriesCard, SharedProps, WatchlistEntry } from '@/types';

interface Line {
    series: SeriesCard;
    status: WatchlistEntry['status'];
    progress: number;
    score: number | null;
}

const order: { status: WatchlistEntry['status']; label: string }[] = [
    { status: 'watching', label: 'Watching' },
    { status: 'completed', label: 'Completed' },
    { status: 'planned', label: 'Plan to watch' },
    { status: 'paused', label: 'Paused' },
    { status: 'dropped', label: 'Dropped' },
];

export default function Watchlist({ profile, lines }: { profile: Profile; lines: Line[] }) {
    const { auth } = usePage<SharedProps>().props;
    const Layout = auth.user ? AppLayout : SiteLayout;

    return (
        <Layout>
            <Head title={`${profile.name}'s watchlist`} />
            <div className={auth.user ? '' : 'mx-auto max-w-5xl px-[max(16px,env(safe-area-inset-left))] py-8'}>
                <Link href={`/@${profile.handle}`} className="text-sm">
                    ← {profile.name}
                </Link>
                <h1 className="mt-2 mb-8 font-display text-4xl">Watchlist</h1>
                {lines.length === 0 ? <p className="font-hand text-xl text-pencil">Nothing here yet.</p> : null}
                {order.map(({ status, label }) => {
                    const group = lines.filter((line) => line.status === status);
                    if (!group.length) return null;

                    return (
                        <section key={status} className="mb-10">
                            <h2 className="mb-4 flex items-baseline gap-3 font-display text-2xl">
                                {label} <span className="font-dot text-base text-pencil">{group.length}</span>
                            </h2>
                            <ul className="grid grid-cols-2 gap-4 sm:grid-cols-4 lg:grid-cols-6">
                                {group.map((line) => (
                                    <li key={line.series.id}>
                                        <Link href={`/series/${line.series.slug}`} className="block no-underline">
                                            <SeriesCover
                                                id={line.series.id}
                                                title={line.series.title}
                                                native={line.series.title_native}
                                                size="sm"
                                            />
                                            <p className="mt-1 font-dot text-xs text-pencil">
                                                EP {line.progress}/{line.series.episodes_count}
                                                {line.score ? ` · ${line.score}/10` : ''}
                                            </p>
                                        </Link>
                                    </li>
                                ))}
                            </ul>
                        </section>
                    );
                })}
            </div>
        </Layout>
    );
}
