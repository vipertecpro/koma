import { router } from '@inertiajs/react';
import { Button, Icon, Progress } from '@koma/ui';

import type { SeriesCard, WatchlistEntry } from '@/types';

const statuses: { value: WatchlistEntry['status']; label: string }[] = [
    { value: 'watching', label: 'Watching' },
    { value: 'completed', label: 'Completed' },
    { value: 'planned', label: 'Plan to watch' },
    { value: 'paused', label: 'Paused' },
    { value: 'dropped', label: 'Dropped' },
];

/** Status, progress and score for one series. Every change saves straight away. */
export default function WatchlistControl({ series, entry }: { series: SeriesCard; entry: WatchlistEntry | null }) {
    const save = (changes: Partial<WatchlistEntry>) =>
        router.put(
            `/series/${series.slug}/watchlist`,
            {
                status: entry?.status ?? 'watching',
                progress: entry?.progress ?? 0,
                score: entry?.score ?? null,
                ...changes,
            },
            { preserveScroll: true },
        );

    if (!entry) {
        return (
            <div className="flex flex-wrap gap-2">
                <Button variant="primary" size="lg" onClick={() => save({ status: 'watching', progress: 0 })}>
                    <Icon name="plus" size={18} />
                    Add to watchlist
                </Button>
                <Button size="lg" onClick={() => save({ status: 'planned', progress: 0 })}>
                    <Icon name="bookmark" size={17} />
                    Plan to watch
                </Button>
            </div>
        );
    }

    const total = Math.max(series.episodes_count, 1);

    return (
        <div className="grid max-w-md gap-4 rounded-lg border border-line bg-[color-mix(in_oklab,var(--k-surface)_80%,transparent)] p-4 backdrop-blur-md">
            <div className="flex flex-wrap items-center gap-2">
                <label className="sr-only" htmlFor="watch-status">
                    Status
                </label>
                <select
                    id="watch-status"
                    className="k-select w-auto min-w-36"
                    value={entry.status}
                    onChange={(event) => save({ status: event.target.value as WatchlistEntry['status'] })}
                >
                    {statuses.map((status) => (
                        <option key={status.value} value={status.value}>
                            {status.label}
                        </option>
                    ))}
                </select>
                <label className="sr-only" htmlFor="watch-score">
                    Your score
                </label>
                <select
                    id="watch-score"
                    className="k-select w-auto"
                    value={entry.score ?? ''}
                    onChange={(event) => save({ score: event.target.value ? Number(event.target.value) : null })}
                >
                    <option value="">No score</option>
                    {[10, 9, 8, 7, 6, 5, 4, 3, 2, 1].map((score) => (
                        <option key={score} value={score}>
                            {score} / 10
                        </option>
                    ))}
                </select>
                <Button
                    variant="ghost"
                    size="sm"
                    className="ml-auto"
                    onClick={() => router.delete(`/series/${series.slug}/watchlist`, { preserveScroll: true })}
                >
                    Remove
                </Button>
            </div>

            <div className="grid gap-2.5">
                <div className="flex items-center gap-3">
                    <Button
                        size="sm"
                        className="k-button--icon"
                        onClick={() => save({ progress: Math.max(0, entry.progress - 1) })}
                        disabled={entry.progress === 0}
                        aria-label="One episode less"
                    >
                        <Icon name="chevronLeft" size={16} />
                    </Button>
                    <span className="flex-1 text-center text-sm text-muted">
                        Episode <b className="k-num font-semibold text-fg">{entry.progress}</b> of{' '}
                        <span className="k-num">{series.episodes_count}</span>
                    </span>
                    <Button
                        size="sm"
                        className="k-button--icon"
                        onClick={() => save({ progress: Math.min(series.episodes_count, entry.progress + 1) })}
                        disabled={entry.progress >= series.episodes_count}
                        aria-label="One more episode watched"
                    >
                        <Icon name="chevronRight" size={16} />
                    </Button>
                </div>
                <Progress value={entry.progress} max={total} label={`${entry.progress} of ${total} episodes watched`} />
            </div>
        </div>
    );
}
