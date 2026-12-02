import { Head, Link, router } from '@inertiajs/react';
import { Backdrop, Button, Icon, Poster, buttonClass, seriesTheme } from '@koma/ui';
import { useState } from 'react';

import AppShell from '../../components/AppShell';
import { NoPosts, PostList } from '../../components/Post';
import type { EpisodeLine, Post, SeriesCard } from '../../types';

/**
 * One episode, in its series' colour: the number set large behind the title, the way to mark it
 * watched, and its discussion, which stays under the spoiler shield until the fan catches up.
 */
export default function Episode({
    series,
    episode,
    watched,
    covered,
    previous,
    next,
    posts,
    older,
}: {
    series: SeriesCard;
    episode: EpisodeLine;
    watched: boolean;
    covered: boolean;
    previous: number | null;
    next: number | null;
    posts: Post[];
    older: number | null;
}) {
    const [marking, setMarking] = useState(false);
    const pad = (number: number) => String(number).padStart(2, '0');

    function markWatched() {
        router.post(
            `/series/${series.slug}/episodes/${episode.number}/watched`,
            {},
            { preserveScroll: true, onStart: () => setMarking(true), onFinish: () => setMarking(false) },
        );
    }

    return (
        <AppShell title={`Episode ${episode.number}`} back={`/series/${series.slug}`} immersive>
            <Head title={`${series.title} · Episode ${episode.number}`} />

            <div className="themed-page k-themed" style={seriesTheme(series.theme_colour)}>
                <section className="hero hero--episode" aria-labelledby="episode-title">
                    <Backdrop src={series.cover_url}>
                        <span className="hero__numeral k-num">{pad(episode.number)}</span>
                    </Backdrop>

                    <Link href={`/series/${series.slug}`} className="series-link">
                        <Poster
                            id={series.id}
                            title={series.title}
                            native={series.title_native}
                            src={series.cover_url}
                            colour={series.theme_colour}
                            className="series-link__poster"
                            eager
                        />
                        <span className="series-link__text">
                            <span className="series-link__title">{series.title}</span>
                            {series.title_native ? (
                                <span className="series-link__native k-series-ink" lang="ja">
                                    {series.title_native}
                                </span>
                            ) : null}
                        </span>
                        <Icon name="chevronRight" size={16} className="list__chevron" />
                    </Link>

                    <div className="hero__titles">
                        <p className="k-eyebrow k-series-ink">
                            Episode <span className="k-num">{pad(episode.number)}</span>
                            {series.episodes_count ? (
                                <>
                                    {' '}
                                    of <span className="k-num">{pad(series.episodes_count)}</span>
                                </>
                            ) : null}
                        </p>
                        <h1 id="episode-title" className="hero__title">
                            {episode.title}
                        </h1>
                        <p className="hero__romaji">
                            {[episode.aired ? `Aired ${episode.aired}` : 'Not aired yet', `${episode.duration_minutes} min`].join(
                                ' · ',
                            )}
                        </p>
                    </div>

                    {watched ? (
                        <p className="watched-note">
                            <Icon name="check" size={16} strokeWidth={2.4} />
                            You've watched this one
                        </p>
                    ) : (
                        <Button variant="primary" size="lg" className="k-button--block" onClick={markWatched} disabled={marking}>
                            <Icon name="check" size={18} strokeWidth={2.2} />
                            {marking ? 'Saving…' : "I've watched it"}
                        </Button>
                    )}
                </section>

                <section className="section" aria-labelledby="discussion">
                    <div className="section__head">
                        <h2 id="discussion" className="k-eyebrow">
                            Discussion
                        </h2>
                        <Link
                            href={`/create?series=${series.slug}&ep=${episode.number}`}
                            className={buttonClass('primary', '', 'sm')}
                        >
                            <Icon name="edit" size={15} />
                            Post
                        </Link>
                    </div>
                    <p className="k-hint">
                        {covered
                            ? 'Spoilers stay covered until you mark this watched, or a month after it airs.'
                            : watched
                              ? 'You’ve seen this, so spoilers about it are open.'
                              : 'This aired a while ago, so spoilers about it are open to everyone.'}
                    </p>
                    <PostList
                        posts={posts}
                        older={older}
                        empty={
                            <NoPosts title={`Nothing about episode ${episode.number} yet`}>
                                Be the first: reactions, theories and fan art collect here, behind the spoiler shield.
                            </NoPosts>
                        }
                    />
                </section>

                <nav className="ep-nav" aria-label="Episodes">
                    {previous !== null ? (
                        <Link href={`/series/${series.slug}/episodes/${previous}`} className={buttonClass()}>
                            <Icon name="chevronLeft" size={16} />
                            <span>
                                EP <span className="k-num">{pad(previous)}</span>
                            </span>
                        </Link>
                    ) : (
                        <span />
                    )}
                    {next !== null ? (
                        <Link href={`/series/${series.slug}/episodes/${next}`} className={buttonClass('secondary', 'ep-nav__next')}>
                            <span>
                                EP <span className="k-num">{pad(next)}</span>
                            </span>
                            <Icon name="chevronRight" size={16} />
                        </Link>
                    ) : null}
                </nav>
            </div>
        </AppShell>
    );
}
