import { Head, Link } from '@inertiajs/react';
import { Avatar, EmptyState, Icon, Poster, Progress, buttonClass } from '@koma/ui';
import { useState } from 'react';

import AppLayout from '@/layouts/AppLayout';
import type { Profile, SeriesCard, WatchlistEntry } from '@/types';

interface Line {
    series: SeriesCard;
    status: WatchlistEntry['status'];
    progress: number;
    score: number | null;
}

const ORDER: { status: WatchlistEntry['status']; label: string }[] = [
    { status: 'watching', label: 'Watching' },
    { status: 'completed', label: 'Completed' },
    { status: 'planned', label: 'Plan to watch' },
    { status: 'paused', label: 'Paused' },
    { status: 'dropped', label: 'Dropped' },
];

/** Everything a fan is watching, has watched, or means to, grouped by status. */
export default function Watchlist({ profile, lines }: { profile: Profile; lines: Line[] }) {
    const groups = ORDER.map((group) => ({
        ...group,
        lines: lines.filter((line) => line.status === group.status),
    })).filter((group) => group.lines.length);
    const [current, setCurrent] = useState<WatchlistEntry['status'] | 'all'>('all');
    const shown = current === 'all' ? groups : groups.filter((group) => group.status === current);

    return (
        <AppLayout>
            <Head title={`${profile.name}'s watchlist`} />
            <div className="k-page grid gap-8 pt-8 md:pt-12">
                <header className="grid gap-4">
                    <Link
                        href={`/@${profile.handle}`}
                        className="inline-flex items-center gap-2 justify-self-start text-sm text-muted no-underline hover:text-fg"
                    >
                        <Avatar src={profile.avatar_url} name={profile.name} size={22} />
                        {profile.name}
                    </Link>
                    <div className="flex flex-wrap items-end justify-between gap-4">
                        <h1 className="m-0 text-[clamp(30px,4.4vw,44px)] leading-tight font-semibold tracking-[-0.03em]">
                            Watchlist
                        </h1>
                        {groups.length > 1 ? (
                            <div className="k-segmented max-w-full overflow-x-auto" role="group" aria-label="Show">
                                <button
                                    type="button"
                                    aria-pressed={current === 'all'}
                                    onClick={() => setCurrent('all')}
                                >
                                    All <span className="k-num ml-1.5 text-subtle">{lines.length}</span>
                                </button>
                                {groups.map((group) => (
                                    <button
                                        key={group.status}
                                        type="button"
                                        aria-pressed={current === group.status}
                                        onClick={() => setCurrent(group.status)}
                                    >
                                        {group.label}{' '}
                                        <span className="k-num ml-1.5 text-subtle">{group.lines.length}</span>
                                    </button>
                                ))}
                            </div>
                        ) : null}
                    </div>
                </header>

                {lines.length === 0 ? (
                    <EmptyState
                        title="Nothing here yet"
                        action={
                            <Link href="/series" className={buttonClass('primary')}>
                                Browse series
                            </Link>
                        }
                    >
                        Series land here when they’re added from their page.
                    </EmptyState>
                ) : null}

                {shown.map((group) => (
                    <section key={group.status} aria-labelledby={`group-${group.status}`}>
                        <div className="k-section-head">
                            <h2 id={`group-${group.status}`}>
                                {group.label}{' '}
                                <span className="k-num ml-1 text-sm font-normal text-subtle">{group.lines.length}</span>
                            </h2>
                        </div>
                        <ul className="m-0 grid list-none grid-cols-2 gap-x-4 gap-y-7 p-0 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6">
                            {group.lines.map((line) => (
                                <li key={line.series.id}>
                                    <Link
                                        href={`/series/${line.series.slug}`}
                                        className="grid content-start gap-2.5 no-underline"
                                    >
                                        <Poster
                                            id={line.series.id}
                                            title={line.series.title}
                                            native={line.series.title_native}
                                            src={line.series.cover_url}
                                            colour={line.series.theme_colour}
                                        />
                                        <Progress
                                            value={
                                                line.status === 'completed' ? line.series.episodes_count : line.progress
                                            }
                                            max={Math.max(line.series.episodes_count, 1)}
                                            label={`${line.progress} of ${line.series.episodes_count} episodes watched`}
                                        />
                                        <span className="grid gap-1">
                                            <span className="k-clamp-2 text-sm leading-snug font-medium text-fg">
                                                {line.series.title}
                                            </span>
                                            <span className="flex items-center gap-2 text-xs text-subtle">
                                                <span className="k-num">
                                                    EP {line.progress} / {line.series.episodes_count}
                                                </span>
                                                {line.score ? (
                                                    <span className="k-score">
                                                        <Icon name="star" size={11} strokeWidth={2.2} />
                                                        {line.score}
                                                    </span>
                                                ) : null}
                                            </span>
                                        </span>
                                    </Link>
                                </li>
                            ))}
                        </ul>
                    </section>
                ))}
            </div>
        </AppLayout>
    );
}
