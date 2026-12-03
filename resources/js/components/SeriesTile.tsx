import { Link } from '@inertiajs/react';
import { Icon, Poster, Progress, formatName, originName } from '@koma/ui';

import type { SeriesCard } from '@/types';

/** A series in a grid or rail: the poster, its title, and a line of facts. */
export default function SeriesTile({
    series,
    eager = false,
    progress,
}: {
    series: SeriesCard;
    eager?: boolean;
    progress?: number;
}) {
    const facts = [series.year, formatName(series.format), originName(series.country)].filter(Boolean).join(' · ');

    return (
        <Link href={`/series/${series.slug}`} className="group relative grid content-start gap-2.5 no-underline">
            <Poster
                id={series.id}
                title={series.title}
                native={series.title_native}
                src={series.cover_url}
                colour={series.theme_colour}
                eager={eager}
            />
            {series.status === 'airing' ? (
                <span className="k-chip k-chip--airing absolute top-2 left-2 bg-[color-mix(in_oklab,var(--k-bg)_78%,transparent)] backdrop-blur-md">
                    Airing
                </span>
            ) : null}
            {progress !== undefined ? (
                <Progress
                    value={progress}
                    max={Math.max(series.episodes_count, 1)}
                    label={`${progress} of ${series.episodes_count} episodes watched`}
                />
            ) : null}
            <span className="grid gap-1">
                <span className="k-clamp-2 text-sm leading-snug font-medium text-fg">{series.title}</span>
                <span className="flex items-center gap-2 text-xs text-subtle">
                    {progress !== undefined ? `EP ${progress} / ${series.episodes_count}` : facts}
                    {series.score && progress === undefined ? (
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
