import { Head, Link, router, usePage } from '@inertiajs/react';
import { Button, Panel, SpoilerShield, buttonClass } from '@koma/ui';

import AppLayout from '@/layouts/AppLayout';
import SiteLayout from '@/layouts/SiteLayout';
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
    const Layout = auth.user ? AppLayout : SiteLayout;
    const base = `/series/${series.slug}/ep`;

    return (
        <Layout>
            <Head title={`${series.title} · Episode ${episode.number}`} />
            <div className={auth.user ? '' : 'mx-auto max-w-3xl px-[max(16px,env(safe-area-inset-left))] py-8'}>
                <Link href={`/series/${series.slug}`} className="text-sm">
                    ← {series.title}
                </Link>
                <p className="mt-3 font-dot text-sm text-spot">
                    EPISODE {String(episode.number).padStart(2, '0')} · {episode.aired ?? 'NOT AIRED YET'} ·{' '}
                    {episode.duration_minutes} MIN
                </p>
                <h1 className="mt-1 font-display text-[clamp(28px,5vw,42px)] leading-tight">{episode.title}</h1>

                <div className="mt-6 flex flex-wrap items-center gap-3">
                    {auth.user ? (
                        entry && (entry.status === 'completed' || entry.progress >= episode.number) ? (
                            <span className="k-chip k-chip--marker">You've watched this</span>
                        ) : (
                            <Button
                                variant="spot"
                                onClick={() =>
                                    router.post(`${base}/${episode.number}/watched`, {}, { preserveScroll: true })
                                }
                            >
                                I've watched it
                            </Button>
                        )
                    ) : (
                        <Link href="/join" className={buttonClass('spot')}>
                            Join to track episodes
                        </Link>
                    )}
                </div>

                <h2 className="mt-10 mb-3 font-display text-2xl">Discussion</h2>
                {covered ? (
                    <SpoilerShield label={`${series.title} EP ${episode.number}`} className="min-h-48">
                        <div className="grid min-h-48 place-items-center p-6 text-center">
                            <p className="font-hand text-xl">The episode thread opens with posts in milestone 3.</p>
                        </div>
                    </SpoilerShield>
                ) : (
                    <Panel tone="light" className="grid min-h-48 place-items-center p-6 text-center">
                        <p className="font-hand text-xl">The episode thread opens with posts in milestone 3.</p>
                    </Panel>
                )}
                <p className="mt-3 text-sm text-pencil">
                    {covered
                        ? 'Covered because your watchlist says you haven’t seen this yet. It opens when you mark it watched, or a month after it airs.'
                        : 'Open: you’ve seen it, or it aired long enough ago.'}
                </p>

                <nav className="mt-8 flex justify-between gap-3" aria-label="Episodes">
                    {previous ? (
                        <Link href={`${base}/${previous}`} className={buttonClass()}>
                            ← EP {previous}
                        </Link>
                    ) : (
                        <span />
                    )}
                    {next ? (
                        <Link href={`${base}/${next}`} className={buttonClass()}>
                            EP {next} →
                        </Link>
                    ) : null}
                </nav>
            </div>
        </Layout>
    );
}
