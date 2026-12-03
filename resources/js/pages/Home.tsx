import { Head, InfiniteScroll, Link, router } from '@inertiajs/react';
import { Avatar, Button, EmptyState, Icon, Poster, Progress, buttonClass } from '@koma/ui';
import type { CSSProperties, ReactNode } from 'react';

import { BirthdayTile, OshiPanel } from '@/components/Bonds';
import { PostCard } from '@/components/Post';
import SeriesTile from '@/components/SeriesTile';
import VerifiedBadge from '@/components/VerifiedBadge';
import AppLayout from '@/layouts/AppLayout';
import type { CharacterSpotlight, OshiCard, PersonSummary, Post, Profile, SeriesCard } from '@/types';

interface Continuing {
    series: SeriesCard;
    progress: number;
}

interface Props {
    me: Profile;
    /** Merged page by page as the reader scrolls. */
    feed: { data: Post[] };
    oshi: OshiCard | null;
    continuing: Continuing[];
    born_today: CharacterSpotlight[];
    suggestions: PersonSummary[];
}

/**
 * A fan's home: their feed (their own posts, the fans they follow and the series they watch,
 * newest first), with their 推し, where they left off, birthdays and people to follow beside it.
 * Featured, Popular, Airing and Highest rated live in Browse now: an endless feed never reaches
 * anything under it.
 */
export default function Home({ me, feed, oshi, continuing, born_today, suggestions }: Props) {
    const posts = feed.data;

    return (
        <AppLayout>
            <Head title="Home" />

            <header className="k-page flex flex-wrap items-end justify-between gap-4 pt-8 md:pt-12">
                <div className="grid gap-1.5">
                    <p className="k-eyebrow m-0">
                        <span className="font-jp">おかえり</span> · Welcome back
                    </p>
                    <h1 className="m-0 text-[clamp(28px,4vw,40px)] leading-tight font-semibold tracking-[-0.03em]">
                        {me.name.split(' ')[0]}
                    </h1>
                </div>
                <Link href="/series" className={buttonClass('secondary', '', 'sm')}>
                    <Icon name="compass" size={16} />
                    Browse series
                </Link>
            </header>

            {/* Phones: the 推し, then Continue watching as one sideways row, above the feed. */}
            {oshi || continuing.length ? (
                <section className="k-page mt-6 grid gap-4 lg:hidden" aria-label="Your shows">
                    {oshi ? <OshiPanel oshi={oshi} /> : null}
                    {continuing.length ? (
                        <div className="k-rail pb-1" style={{ '--k-rail-item': '120px' } as CSSProperties}>
                            {continuing.map(({ series, progress }, index) => (
                                <SeriesTile key={series.id} series={series} progress={progress} eager={index < 3} />
                            ))}
                        </div>
                    ) : null}
                </section>
            ) : null}

            <div className="k-page mt-6 grid items-start gap-8 lg:mt-8 lg:grid-cols-[minmax(0,640px)_minmax(0,1fr)] xl:gap-12">
                <section className="grid min-w-0 gap-4" aria-labelledby="feed-title">
                    <h2 id="feed-title" className="sr-only">
                        Your feed
                    </h2>
                    <Composer me={me} />

                    {posts.length === 0 ? (
                        <QuietFeed suggestions={suggestions} />
                    ) : (
                        <InfiniteScroll
                            data="feed"
                            preserveUrl
                            buffer={600}
                            manualAfter={5}
                            className="k-post-feed k-home-feed"
                            itemsElement="#feed-items"
                            loading={<FeedStatus>Loading older posts…</FeedStatus>}
                            next={({ fetch, hasMore, loading, manualMode }) => {
                                if (!hasMore) return <FeedEnd />;
                                return manualMode && !loading ? (
                                    <Button variant="secondary" onClick={fetch}>
                                        Show older posts
                                    </Button>
                                ) : null;
                            }}
                        >
                            {({ loading }) => (
                                <div id="feed-items" role="feed" aria-busy={loading} className="k-post-list">
                                    {posts.map((post) => (
                                        <PostCard key={post.id} post={post} />
                                    ))}
                                </div>
                            )}
                        </InfiniteScroll>
                    )}
                </section>

                <aside className="hidden content-start gap-8 lg:sticky lg:top-[calc(var(--k-header)+24px)] lg:grid">
                    {oshi ? <OshiPanel oshi={oshi} /> : null}
                    <ContinueList me={me} continuing={continuing} />
                    {born_today.length ? <BornToday characters={born_today} /> : null}
                    {suggestions.length ? <People suggestions={suggestions} /> : null}
                </aside>
            </div>
        </AppLayout>
    );
}

function FeedStatus({ children }: { children: ReactNode }) {
    return (
        <p className="m-0 py-4 text-center text-sm text-muted" role="status">
            {children}
        </p>
    );
}

/** Under the last post, once there is no older page to load. */
function FeedEnd() {
    return (
        <p className="k-home-feed__end m-0 py-6 text-center text-sm text-subtle">
            That's everything from the fans you follow and the series you watch.
        </p>
    );
}

/** A one-line prompt to post, so the feed isn't only for reading. */
function Composer({ me }: { me: Profile }) {
    return (
        <Link
            href="/create"
            className="k-card flex items-center gap-3 p-3 text-muted no-underline hover:border-line-strong"
        >
            <Avatar src={me.avatar_url} name={me.name} size={36} />
            <span className="flex-1 text-sm">What are you watching?</span>
            <span className={buttonClass('primary', '', 'sm')}>Post</span>
        </Link>
    );
}

/** New accounts, and anyone who follows nobody and watches nothing, start here. */
function QuietFeed({ suggestions }: { suggestions: PersonSummary[] }) {
    return (
        <div className="grid gap-6">
            <EmptyState
                title="Your feed is quiet"
                action={
                    <Link href="/series" className={buttonClass('primary', '', 'sm')}>
                        Find a series
                    </Link>
                }
            >
                Follow a few fans or add what you're watching, and their posts arrive here, newest first.
            </EmptyState>
            {suggestions.length ? (
                <div className="lg:hidden">
                    <People suggestions={suggestions} />
                </div>
            ) : null}
        </div>
    );
}

function ContinueList({ me, continuing }: { me: Profile; continuing: Continuing[] }) {
    if (continuing.length === 0) {
        return (
            <section className="k-card grid gap-3 p-4">
                <b className="text-sm">Your watchlist is empty</b>
                <span className="text-sm text-muted">
                    Add what you're watching: Koma keeps your place and fills your feed with its posts.
                </span>
                <Link href="/series" className={buttonClass('secondary', 'justify-self-start', 'sm')}>
                    Find a series
                </Link>
            </section>
        );
    }

    return (
        <section aria-labelledby="continue-title">
            <div className="k-section-head">
                <h2 id="continue-title" className="text-base">
                    Continue watching
                </h2>
                <Link href={`/@${me.handle}/watchlist`} className="inline-flex items-center gap-1 text-sm">
                    Watchlist
                    <Icon name="chevronRight" size={15} />
                </Link>
            </div>
            <ul className="m-0 grid list-none gap-3 p-0">
                {continuing.slice(0, 4).map(({ series, progress }) => (
                    <li key={series.id}>
                        <Link href={`/series/${series.slug}`} className="flex items-center gap-3 no-underline">
                            <span className="w-11 shrink-0">
                                <Poster
                                    id={series.id}
                                    title={series.title}
                                    native={series.title_native}
                                    src={series.cover_url}
                                    colour={series.theme_colour}
                                />
                            </span>
                            <span className="grid min-w-0 flex-1 gap-1.5">
                                <span className="truncate text-sm font-medium text-fg">{series.title}</span>
                                <Progress
                                    value={progress}
                                    max={Math.max(series.episodes_count, 1)}
                                    label={`Episode ${progress} of ${series.episodes_count}`}
                                />
                            </span>
                        </Link>
                    </li>
                ))}
            </ul>
        </section>
    );
}

function BornToday({ characters }: { characters: CharacterSpotlight[] }) {
    return (
        <section aria-labelledby="born-title">
            <div className="k-section-head">
                <h2 id="born-title" className="text-base">
                    Born today <span className="font-jp text-[0.8em] font-normal text-muted">お誕生日</span>
                </h2>
            </div>
            <div className="grid grid-cols-3 gap-3">
                {characters.slice(0, 3).map((character) => (
                    <BirthdayTile key={character.slug} character={character} />
                ))}
            </div>
        </section>
    );
}

function People({ suggestions }: { suggestions: PersonSummary[] }) {
    return (
        <section aria-labelledby="people-title">
            <div className="k-section-head">
                <h2 id="people-title" className="text-base">
                    People to follow
                </h2>
            </div>
            <ul className="m-0 grid list-none gap-2 p-0">
                {suggestions.map((person) => (
                    <li key={person.id} className="flex items-center gap-3">
                        <Link
                            href={`/@${person.handle}`}
                            className="flex min-w-0 flex-1 items-center gap-3 no-underline"
                        >
                            <Avatar src={person.avatar_url} name={person.name} size={36} />
                            <span className="grid min-w-0">
                                <span className="flex items-center gap-1 text-sm font-semibold text-fg">
                                    <span className="truncate">{person.name}</span>
                                    {person.verified ? <VerifiedBadge /> : null}
                                </span>
                                <span className="truncate text-xs text-subtle">@{person.handle}</span>
                            </span>
                        </Link>
                        <Button
                            size="sm"
                            onClick={() =>
                                router.post(`/@${person.handle}/follow`, {}, { preserveScroll: true, reset: ['feed'] })
                            }
                        >
                            Follow
                        </Button>
                    </li>
                ))}
            </ul>
        </section>
    );
}
