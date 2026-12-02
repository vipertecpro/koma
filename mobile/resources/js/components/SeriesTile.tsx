import { Link } from '@inertiajs/react';
import { Icon, Poster, Progress, formatName, seriesTheme } from '@koma/ui';

import type { SeriesCard } from '../types';

/**
 * A series in a grid or rail: the poster, its title, and a line of facts. With `progress` it is
 * a "continue watching" tile, and the progress bar takes the series' colour.
 */
export default function SeriesTile({
    series,
    eager = false,
    progress,
}: {
    series: SeriesCard;
    eager?: boolean;
    progress?: number;
}) {
    const facts = [series.year, formatName(series.format)].filter(Boolean).join(' · ');
    const continuing = progress !== undefined;

    return (
        <Link
            href={`/series/${series.slug}`}
            className={continuing ? 'tile k-themed' : 'tile'}
            style={continuing ? seriesTheme(series.theme_colour) : undefined}
        >
            <span className="tile__art">
                <Poster
                    id={series.id}
                    title={series.title}
                    native={series.title_native}
                    src={series.cover_url}
                    colour={series.theme_colour}
                    eager={eager}
                />
                {series.status === 'airing' && !continuing ? (
                    <span className="k-chip k-chip--airing tile__badge">Airing</span>
                ) : null}
            </span>
            {continuing ? (
                <Progress
                    value={progress}
                    max={Math.max(series.episodes_count, 1)}
                    label={`${progress} of ${series.episodes_count} episodes watched`}
                />
            ) : null}
            <span className="tile__text">
                <span className="tile__title k-clamp-2">{series.title}</span>
                <span className="tile__meta">
                    {continuing ? (
                        <span className="k-num">
                            EP {progress} / {series.episodes_count}
                        </span>
                    ) : (
                        facts
                    )}
                    {series.score && !continuing ? (
                        <span className="k-score">
                            <Icon name="star" size={11} strokeWidth={2.2} />
                            {series.score.toFixed(1)}
                        </span>
                    ) : null}
                </span>
            </span>
        </Link>
    );
}
