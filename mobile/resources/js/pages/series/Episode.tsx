import { Head, Link, router } from '@inertiajs/react';
import { Button, Panel, SpoilerShield, buttonClass } from '@koma/ui';
import { useState } from 'react';

import AppShell from '../../components/AppShell';
import type { EpisodeLine, SeriesCard } from '../../types';

export default function Episode({
    series,
    episode,
    watched,
    covered,
    previous,
    next,
}: {
    series: SeriesCard;
    episode: EpisodeLine;
    watched: boolean;
    covered: boolean;
    previous: number | null;
    next: number | null;
}) {
    const [marking, setMarking] = useState(false);
    const number = String(episode.number).padStart(2, '0');

    function markWatched() {
        router.post(
            `/series/${series.slug}/episodes/${episode.number}/watched`,
            {},
            { preserveScroll: true, onStart: () => setMarking(true), onFinish: () => setMarking(false) },
        );
    }

    const discussion = (
        <Panel tone="light" className="placeholder">
            <p className="k-hand">Episode {episode.number} discussion arrives in milestone 3. Nothing has been drawn here yet!</p>
        </Panel>
    );

    return (
        <AppShell title={`EP ${number}`} back={`/series/${series.slug}`}>
            <Head title={`${series.title} · Episode ${episode.number}`} />

            <section className="episode-head">
                <Link href={`/series/${series.slug}`} className="episode-head__series">
                    {series.title}
                </Link>
                <p className="episode-head__number k-dot">
                    EPISODE {number} / {String(series.episodes_count).padStart(2, '0')}
                </p>
                <h2 className="episode-head__title">{episode.title}</h2>
                <p className="episode-head__meta">
                    {[episode.aired ? `Aired ${episode.aired}` : 'Not aired yet', `${episode.duration_minutes} min`].join(
                        ' · ',
                    )}
                </p>
                {watched ? (
                    <span className="k-chip k-chip--marker">Watched</span>
                ) : (
                    <Button variant="spot" onClick={markWatched} disabled={marking}>
                        {marking ? 'Saving…' : "I've watched it"}
                    </Button>
                )}
            </section>

            {covered ? (
                <SpoilerShield label={`Episode ${episode.number} discussion`}>{discussion}</SpoilerShield>
            ) : (
                discussion
            )}

            <nav className="episode-nav" aria-label="Episodes">
                {previous !== null ? (
                    <Link href={`/series/${series.slug}/episodes/${previous}`} className={buttonClass()}>
                        ← EP {String(previous).padStart(2, '0')}
                    </Link>
                ) : (
                    <span />
                )}
                {next !== null ? (
                    <Link href={`/series/${series.slug}/episodes/${next}`} className={buttonClass()}>
                        EP {String(next).padStart(2, '0')} →
                    </Link>
                ) : null}
            </nav>
        </AppShell>
    );
}
