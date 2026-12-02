import { router } from '@inertiajs/react';
import { Button, Icon, Progress } from '@koma/ui';
import { useState } from 'react';

import type { SeriesCard, WatchStatus, WatchlistEntry } from '../types';

const statuses: { value: WatchStatus; label: string }[] = [
    { value: 'watching', label: 'Watching' },
    { value: 'completed', label: 'Completed' },
    { value: 'planned', label: 'Plan to watch' },
    { value: 'paused', label: 'Paused' },
    { value: 'dropped', label: 'Dropped' },
];

/**
 * Status, progress and score for one series. Every change saves straight away; while it saves,
 * the controls wait so two taps can't race each other. Inside a themed page the primary button
 * and the progress bar take the series' colour.
 */
export default function WatchlistControl({ series, entry }: { series: SeriesCard; entry: WatchlistEntry | null }) {
    const [saving, setSaving] = useState(false);

    function save(changes: Partial<Pick<WatchlistEntry, 'status' | 'progress' | 'score'>>) {
        router.put(
            `/series/${series.slug}/watchlist`,
            {
                status: entry?.status ?? 'watching',
                progress: entry?.progress ?? 0,
                score: entry?.score ?? null,
                ...changes,
            },
            { preserveScroll: true, onStart: () => setSaving(true), onFinish: () => setSaving(false) },
        );
    }

    if (!entry) {
        return (
            <div className="watch" aria-busy={saving}>
                <Button
                    variant="primary"
                    size="lg"
                    className="watch__add"
                    disabled={saving}
                    onClick={() => save({ status: 'watching', progress: 0 })}
                >
                    <Icon name="plus" size={18} strokeWidth={2.2} />
                    Add to watchlist
                </Button>
                <Button size="lg" disabled={saving} onClick={() => save({ status: 'planned', progress: 0 })}>
                    <Icon name="bookmark" size={17} />
                    Plan to watch
                </Button>
            </div>
        );
    }

    const total = Math.max(series.episodes_count, 1);

    return (
        <section className="watch-card" aria-label="Your watchlist" aria-busy={saving}>
            <div className="watch-card__row">
                <label className="sr-only" htmlFor="watch-status">
                    Status
                </label>
                <select
                    id="watch-status"
                    className="k-select"
                    value={entry.status}
                    disabled={saving}
                    onChange={(event) => save({ status: event.target.value as WatchStatus })}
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
                    className="k-select watch-card__score"
                    value={entry.score ?? ''}
                    disabled={saving}
                    onChange={(event) => save({ score: event.target.value ? Number(event.target.value) : null })}
                >
                    <option value="">No score</option>
                    {Array.from({ length: 10 }, (_, index) => 10 - index).map((score) => (
                        <option key={score} value={score}>
                            {score} / 10
                        </option>
                    ))}
                </select>
            </div>

            <div className="stepper" role="group" aria-label="Progress">
                <Button
                    className="k-button--icon"
                    aria-label="One episode less"
                    disabled={saving || entry.progress <= 0}
                    onClick={() => save({ progress: entry.progress - 1 })}
                >
                    <Icon name="chevronLeft" size={18} strokeWidth={2} />
                </Button>
                <output className="stepper__value" aria-live="polite">
                    Episode <b className="k-num">{entry.progress}</b> of{' '}
                    <span className="k-num">{series.episodes_count}</span>
                </output>
                <Button
                    className="k-button--icon"
                    aria-label="One episode more"
                    disabled={saving || entry.progress >= series.episodes_count}
                    onClick={() => save({ progress: entry.progress + 1 })}
                >
                    <Icon name="chevronRight" size={18} strokeWidth={2} />
                </Button>
            </div>
            <Progress value={entry.progress} max={total} label={`${entry.progress} of ${total} episodes watched`} />
        </section>
    );
}
