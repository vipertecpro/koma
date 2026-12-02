import { router } from '@inertiajs/react';
import { Button } from '@koma/ui';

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
                <Button variant="spot" onClick={() => save({ status: 'watching', progress: 0 })}>
                    Add to watchlist
                </Button>
                <Button onClick={() => save({ status: 'planned', progress: 0 })}>Plan to watch</Button>
            </div>
        );
    }

    return (
        <div className="grid gap-3">
            <div className="flex flex-wrap items-center gap-2">
                <label className="sr-only" htmlFor="watch-status">
                    Status
                </label>
                <select
                    id="watch-status"
                    className="k-select w-auto"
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
                    Score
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
                <button
                    type="button"
                    className="text-sm text-pencil underline"
                    onClick={() => router.delete(`/series/${series.slug}/watchlist`, { preserveScroll: true })}
                >
                    Remove
                </button>
            </div>
            <div className="flex items-center gap-3">
                <Button
                    onClick={() => save({ progress: Math.max(0, entry.progress - 1) })}
                    aria-label="One episode less"
                >
                    −
                </Button>
                <span className="font-dot text-lg tabular-nums">
                    EP {entry.progress} / {series.episodes_count}
                </span>
                <Button
                    onClick={() => save({ progress: Math.min(series.episodes_count, entry.progress + 1) })}
                    aria-label="One more episode watched"
                >
                    +
                </Button>
            </div>
            <div
                className="k-timesheet"
                style={{ ['--k-frames' as string]: Math.min(series.episodes_count, 13) }}
                aria-hidden="true"
            >
                {Array.from({ length: Math.min(series.episodes_count, 104) }, (_, index) => (
                    <i key={index} data-on={index < entry.progress}>
                        {index + 1}
                    </i>
                ))}
            </div>
        </div>
    );
}
