import { Head, Link, router, usePage } from '@inertiajs/react';
import { Backdrop, Button, Icon, Poster, SpoilerShield, buttonClass, seriesTheme } from '@koma/ui';

import AppLayout from '@/layouts/AppLayout';
import type { EpisodeLine, SeriesCard, SharedProps, WatchlistEntry } from '@/types';

interface Props {
    series: SeriesCard;
    episode: EpisodeLine;
    covered: boolean;
    previous: number | null;
    next: number | null;
    entry: WatchlistEntry | null;
}

/** An episode's page. Its discussion stays under the spoiler shield until you've seen it. */
export default function Episode({ series, episode, covered, previous, next, entry }: Props) {
    const { auth } = usePage<SharedProps>().props;
    const base = `/series/${series.slug}/ep`;
    const watched = entry ? entry.status === 'completed' || entry.progress >= episode.number : false;
    const titled = episode.title !== `Episode ${episode.number}`;

    return (
        <AppLayout>
            <Head title={`${series.title} · Episode ${episode.number}`} />
            <div className="k-themed" style={seriesTheme(series.theme_colour)}>
                <section className="relative isolate overflow-hidden">
                    <Backdrop src={series.cover_url} />
                    <div className="k-page grid gap-6 pt-8 pb-10 sm:grid-cols-[120px_1fr] sm:items-end md:pt-12">
                        <Link
                            href={`/series/${series.slug}`}
                            className="hidden no-underline sm:block"
                            aria-hidden="true"
                            tabIndex={-1}
                        >
                            <Poster
                                id={series.id}
                                title={series.title}
                                native={series.title_native}
                                src={series.cover_url}
                                colour={series.theme_colour}
                                eager
                            />
                        </Link>
                        <div className="grid gap-3">
                            <Link
                                href={`/series/${series.slug}`}
                                className="inline-flex items-center gap-1.5 justify-self-start text-sm text-muted no-underline hover:text-fg"
                            >
                                <Icon name="chevronLeft" size={15} />
                                {series.title}
                            </Link>
                            <p className="k-eyebrow k-series-ink m-0">
                                Episode {episode.number}
                                {titled ? '' : ` of ${series.episodes_count}`}
                            </p>
                            <h1 className="m-0 text-[clamp(28px,4.6vw,48px)] leading-[1.05] font-semibold tracking-[-0.03em] text-balance">
                                {titled ? episode.title : `Episode ${episode.number}`}
                            </h1>
                            <p className="m-0 flex flex-wrap items-center gap-x-4 gap-y-1 text-sm text-muted">
                                <span className="inline-flex items-center gap-1.5">
                                    <Icon name="calendar" size={15} />
                                    {episode.aired ?? 'Not aired yet'}
                                </span>
                                <span className="inline-flex items-center gap-1.5">
                                    <Icon name="clock" size={15} />
                                    {episode.duration_minutes} min
                                </span>
                            </p>
                            <div className="mt-2 flex flex-wrap items-center gap-2">
                                {auth.user ? (
                                    watched ? (
                                        <span className="k-chip k-chip--accent">
                                            <Icon name="check" size={14} strokeWidth={2.4} />
                                            You've watched this
                                        </span>
                                    ) : (
                                        <Button
                                            variant="primary"
                                            onClick={() =>
                                                router.post(
                                                    `${base}/${episode.number}/watched`,
                                                    {},
                                                    { preserveScroll: true },
                                                )
                                            }
                                        >
                                            <Icon name="check" size={17} />
                                            I've watched it
                                        </Button>
                                    )
                                ) : (
                                    <Link href="/join" className={buttonClass('primary')}>
                                        Join to track episodes
                                    </Link>
                                )}
                            </div>
                        </div>
                    </div>
                </section>

                <div className="k-page grid max-w-[860px] gap-4">
                    <div className="k-section-head mb-0">
                        <h2>Discussion</h2>
                        <span className="text-xs text-subtle">{covered ? 'Covered for you' : 'Open'}</span>
                    </div>
                    {covered ? (
                        <SpoilerShield label={`${series.title} episode ${episode.number}`}>
                            <Thread />
                        </SpoilerShield>
                    ) : (
                        <div className="k-card">
                            <Thread />
                        </div>
                    )}
                    <p className="m-0 text-sm text-subtle">
                        {covered
                            ? 'Covered because your watchlist says you haven’t seen this yet. It opens when you mark it watched, or a month after it airs.'
                            : 'Open: you’ve seen it, or it aired long enough ago.'}
                    </p>

                    <nav className="mt-6 grid grid-cols-2 gap-3" aria-label="Episodes">
                        {previous ? (
                            <Link href={`${base}/${previous}`} className={buttonClass('secondary', 'justify-start')}>
                                <Icon name="chevronLeft" size={16} />
                                Episode {previous}
                            </Link>
                        ) : (
                            <span />
                        )}
                        {next ? (
                            <Link href={`${base}/${next}`} className={buttonClass('secondary', 'justify-end')}>
                                Episode {next}
                                <Icon name="chevronRight" size={16} />
                            </Link>
                        ) : null}
                    </nav>
                </div>
            </div>
        </AppLayout>
    );
}

function Thread() {
    return (
        <div className="grid min-h-48 place-items-center gap-2 p-8 text-center">
            <Icon name="message" size={28} className="text-subtle" />
            <p className="m-0 font-medium">The episode thread opens with posts in milestone 3.</p>
            <p className="m-0 max-w-[44ch] text-sm text-muted">
                Reactions, theories and clips about this episode will live here, behind the same shield.
            </p>
        </div>
    );
}
