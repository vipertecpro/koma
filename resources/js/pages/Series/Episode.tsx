import { Head, Link, router, usePage } from '@inertiajs/react';
import { Backdrop, Button, Icon, Poster, buttonClass, seriesTheme } from '@koma/ui';

import { NoPosts, PostList } from '@/components/Post';
import AppLayout from '@/layouts/AppLayout';
import type { EpisodeLine, Post, SeriesCard, SharedProps, WatchlistEntry } from '@/types';

interface Props {
    series: SeriesCard;
    episode: EpisodeLine;
    covered: boolean;
    previous: number | null;
    next: number | null;
    entry: WatchlistEntry | null;
    posts: Post[];
    older: number | null;
}

/**
 * An episode's page and what fans have posted about it. Posts marked as spoilers stay under the
 * shield until you've seen the episode; the rest are open to everyone.
 */
export default function Episode({ series, episode, covered, previous, next, entry, posts, older }: Props) {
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

                <div className="k-page grid max-w-[760px] gap-4">
                    <div className="k-section-head mb-0">
                        <h2>Discussion</h2>
                        {auth.user ? (
                            <Link
                                href={`/create?series=${series.slug}&ep=${episode.number}`}
                                className={buttonClass('primary', '', 'sm')}
                            >
                                <Icon name="edit" size={15} />
                                Post about it
                            </Link>
                        ) : null}
                    </div>
                    <p className="m-0 flex items-start gap-2 text-sm text-subtle">
                        <Icon name="shield" size={16} className="mt-0.5 shrink-0" />
                        {covered
                            ? 'Spoilers are covered for you until you mark this watched, or a month after it airs.'
                            : watched
                              ? 'You’ve seen this, so spoilers about it are open.'
                              : 'This aired a while ago, so spoilers about it are open to everyone.'}
                    </p>
                    <PostList
                        posts={posts}
                        older={older}
                        empty={
                            <NoPosts
                                title={`Nothing about episode ${episode.number} yet`}
                                action={
                                    auth.user ? (
                                        <Link
                                            href={`/create?series=${series.slug}&ep=${episode.number}`}
                                            className={buttonClass('secondary', '', 'sm')}
                                        >
                                            Start the discussion
                                        </Link>
                                    ) : (
                                        <Link href="/join" className={buttonClass('secondary', '', 'sm')}>
                                            Join to post
                                        </Link>
                                    )
                                }
                            >
                                Reactions, theories and fan art about this episode collect here, behind the spoiler
                                shield.
                            </NoPosts>
                        }
                    />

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
