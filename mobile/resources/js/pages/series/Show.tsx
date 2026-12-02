import { Head, Link, router } from '@inertiajs/react';
import { Button, Panel, SeriesCover, formatCount, formatName } from '@koma/ui';
import { useState } from 'react';

import AppShell from '../../components/AppShell';
import type { EpisodeLine, SeriesCard, WatchStatus, WatchlistEntry } from '../../types';

const statuses: { value: WatchStatus; label: string }[] = [
    { value: 'watching', label: 'Watching' },
    { value: 'planned', label: 'Plan to watch' },
    { value: 'completed', label: 'Completed' },
    { value: 'paused', label: 'Paused' },
    { value: 'dropped', label: 'Dropped' },
];

export default function Show({
    series,
    synopsis,
    episodes,
    entry,
    covered,
}: {
    series: SeriesCard;
    synopsis: string | null;
    episodes: EpisodeLine[];
    entry: WatchlistEntry | null;
    covered: number[];
}) {
    const facts = [formatName(series.format), series.status, [series.season, series.year].filter(Boolean).join(' '), series.studio]
        .filter(Boolean)
        .join(' · ');

    return (
        <AppShell title={series.title} back="/series">
            <Head title={series.title} />

            <section className="series-head">
                <SeriesCover id={series.id} title={series.title} native={series.title_native} size="sm" />
                <div className="series-head__text">
                    <h2 className="series-head__title">{series.title}</h2>
                    {series.title_native ? <p className="series-head__native">{series.title_native}</p> : null}
                    <p className="series-head__facts">{facts}</p>
                    <p className="series-head__facts k-dot">
                        {series.episodes_count} EPS · {formatCount(series.watchers_count)} WATCHING
                    </p>
                </div>
            </section>

            {series.genres.length ? (
                <ul className="genres" aria-label="Genres">
                    {series.genres.map((genre) => (
                        <li key={genre} className="k-chip">
                            {genre}
                        </li>
                    ))}
                </ul>
            ) : null}

            {synopsis ? <p className="synopsis">{synopsis}</p> : null}

            <WatchlistControl slug={series.slug} total={series.episodes_count} entry={entry} />

            <section aria-labelledby="episodes-title" className="episodes">
                <h2 id="episodes-title" className="section-title">
                    Episodes
                </h2>
                {episodes.length === 0 ? <p className="k-hand empty">No episodes listed yet.</p> : null}
                <ol className="episode-list">
                    {episodes.map((episode) => {
                        const watched = entry !== null && episode.number <= entry.progress;

                        return (
                            <li key={episode.number}>
                                <Link
                                    href={`/series/${series.slug}/episodes/${episode.number}`}
                                    className="episode-row k-panel"
                                    data-watched={watched}
                                >
                                    <span className="episode-row__number k-dot">
                                        EP {String(episode.number).padStart(2, '0')}
                                    </span>
                                    <span className="episode-row__text">
                                        <b>{episode.title}</b>
                                        <span className="episode-row__meta">
                                            {[episode.aired, `${episode.duration_minutes} min`].filter(Boolean).join(' · ')}
                                        </span>
                                    </span>
                                    {watched ? (
                                        <span className="k-chip episode-row__chip">Watched</span>
                                    ) : covered.includes(episode.number) ? (
                                        <span className="k-chip episode-row__chip" title="Its discussion is shielded">
                                            Shielded
                                        </span>
                                    ) : null}
                                </Link>
                            </li>
                        );
                    })}
                </ol>
            </section>
        </AppShell>
    );
}

/** Status, score and progress. Each change saves straight away, like a tap on the web app. */
function WatchlistControl({ slug, total, entry }: { slug: string; total: number; entry: WatchlistEntry | null }) {
    const [saving, setSaving] = useState(false);

    function save(changes: Partial<Pick<WatchlistEntry, 'status' | 'progress' | 'score'>>) {
        router.put(
            `/series/${slug}/watchlist`,
            {
                status: entry?.status ?? 'planned',
                progress: entry?.progress ?? 0,
                score: entry?.score ?? null,
                ...changes,
            },
            { preserveScroll: true, onStart: () => setSaving(true), onFinish: () => setSaving(false) },
        );
    }

    return (
        <Panel as="section" caption="Your watchlist" className="watchlist" aria-busy={saving}>
            <div className="k-field">
                <label className="k-label" htmlFor="watch-status">
                    Status
                </label>
                <select
                    id="watch-status"
                    className="k-select"
                    value={entry?.status ?? ''}
                    disabled={saving}
                    onChange={(event) => save({ status: event.target.value as WatchStatus })}
                >
                    {entry ? null : <option value="">Not on your watchlist</option>}
                    {statuses.map((status) => (
                        <option key={status.value} value={status.value}>
                            {status.label}
                        </option>
                    ))}
                </select>
            </div>

            {entry ? (
                <>
                    <div className="k-field">
                        <span className="k-label" id="watch-progress-label">
                            Progress
                        </span>
                        <div className="stepper" role="group" aria-labelledby="watch-progress-label">
                            <Button
                                aria-label="One episode less"
                                disabled={saving || entry.progress <= 0}
                                onClick={() => save({ progress: entry.progress - 1 })}
                            >
                                −
                            </Button>
                            <output className="stepper__value k-dot" aria-live="polite">
                                {entry.progress} / {total}
                            </output>
                            <Button
                                aria-label="One episode more"
                                disabled={saving || entry.progress >= total}
                                onClick={() => save({ progress: entry.progress + 1 })}
                            >
                                +
                            </Button>
                        </div>
                    </div>

                    <div className="k-field">
                        <label className="k-label" htmlFor="watch-score">
                            Score
                        </label>
                        <select
                            id="watch-score"
                            className="k-select"
                            value={entry.score ?? ''}
                            disabled={saving}
                            onChange={(event) => save({ score: event.target.value ? Number(event.target.value) : null })}
                        >
                            <option value="">No score</option>
                            {Array.from({ length: 10 }, (_, index) => 10 - index).map((score) => (
                                <option key={score} value={score}>
                                    {score}
                                </option>
                            ))}
                        </select>
                    </div>
                </>
            ) : null}
        </Panel>
    );
}
