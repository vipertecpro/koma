import { Head, Link, usePage } from '@inertiajs/react';
import {
    Avatar,
    Backdrop,
    EpisodeStrip,
    Icon,
    Kanji,
    Poster,
    buttonClass,
    formatCount,
    formatName,
    seriesTheme,
} from '@koma/ui';
import { useState } from 'react';

import { PlaceList } from '@/components/Bonds';
import CharacterTile from '@/components/CharacterTile';
import { ExternalLink, Fact } from '@/components/Facts';
import Rail from '@/components/Rail';
import SeriesTile from '@/components/SeriesTile';
import WatchlistControl from '@/components/WatchlistControl';
import AppLayout from '@/layouts/AppLayout';
import type {
    CharacterCard,
    EpisodeLine,
    PersonSummary,
    PlaceLine,
    SeriesCard,
    SharedProps,
    WatchlistEntry,
} from '@/types';

interface Props {
    series: SeriesCard;
    synopsis: string | null;
    synopsis_url: string | null;
    tags: string[];
    mal_id: number | null;
    episodes: EpisodeLine[];
    cast: CharacterCard[];
    similar: SeriesCard[];
    entry: WatchlistEntry | null;
    friends: PersonSummary[];
    places: PlaceLine[];
}

const STATUS: Record<SeriesCard['status'], string> = {
    airing: 'Airing now',
    finished: 'Finished',
    upcoming: 'Upcoming',
};

/**
 * A series takes on its own colour: the hero washes in its key art, the native title is set
 * large behind it, and the actions, progress and tabs below pick up the same hue.
 */
export default function Show({
    series,
    synopsis,
    synopsis_url,
    tags,
    mal_id,
    episodes,
    cast,
    similar,
    entry,
    friends,
    places,
}: Props) {
    const { auth } = usePage<SharedProps>().props;
    const seen = (number: number) => (entry ? entry.status === 'completed' || entry.progress >= number : false);
    const minutes = episodes[0]?.duration_minutes;

    return (
        <AppLayout>
            <Head title={series.title} />
            <div className="k-themed" style={seriesTheme(series.theme_colour)}>
                <section className="relative isolate overflow-hidden">
                    <Backdrop src={series.cover_url}>
                        {series.title_native ? (
                            <Kanji className="absolute top-8 right-[max(16px,calc((100vw_-_var(--k-page))/2))] hidden md:block">
                                {series.title_native}
                            </Kanji>
                        ) : null}
                    </Backdrop>
                    <div className="k-page grid gap-6 pt-8 pb-10 sm:grid-cols-[200px_1fr] sm:gap-8 md:grid-cols-[240px_1fr] md:pt-14 md:pb-14">
                        <Poster
                            id={series.id}
                            title={series.title}
                            native={series.title_native}
                            src={series.cover_url}
                            colour={series.theme_colour}
                            className="w-40 shadow-[var(--k-shadow-2)] sm:w-full"
                            eager
                        />
                        <div className="grid min-w-0 content-end gap-4 md:max-w-[min(720px,100%)]">
                            <p className="k-eyebrow m-0">
                                {[
                                    formatName(series.format),
                                    [seasonName(series.season), series.year].filter(Boolean).join(' '),
                                    series.studio,
                                ]
                                    .filter(Boolean)
                                    .join(' · ')}
                            </p>
                            <div className="grid gap-2">
                                <h1 className="m-0 text-[clamp(32px,5.4vw,60px)] leading-[1.02] font-semibold tracking-[-0.035em] text-balance">
                                    {series.title}
                                </h1>
                                {series.title_romaji ? <p className="m-0 text-muted">{series.title_romaji}</p> : null}
                                {series.title_native ? (
                                    <p className="k-series-ink m-0 font-mincho text-xl font-semibold">
                                        {series.title_native}
                                    </p>
                                ) : null}
                            </div>
                            <div className="flex flex-wrap items-center gap-2">
                                <span className={series.status === 'airing' ? 'k-chip k-chip--airing' : 'k-chip'}>
                                    {STATUS[series.status]}
                                </span>
                                {series.score ? (
                                    <span className="k-chip">
                                        <span className="k-score">
                                            <Icon name="star" size={12} strokeWidth={2.2} />
                                            {series.score.toFixed(2)}
                                        </span>
                                    </span>
                                ) : null}
                                {series.genres.map((genre) => (
                                    <Link
                                        key={genre}
                                        href={`/series?genre=${encodeURIComponent(genre)}`}
                                        className="k-chip no-underline"
                                    >
                                        {genre}
                                    </Link>
                                ))}
                            </div>
                            <p className="m-0 text-sm text-muted">
                                <b className="k-num font-semibold text-fg">{formatCount(series.watchers_count)}</b> fans
                                have it on their watchlist
                            </p>
                            {auth.user ? (
                                <WatchlistControl series={series} entry={entry} />
                            ) : (
                                <div className="flex flex-wrap gap-2">
                                    <Link href="/join" className={buttonClass('primary', '', 'lg')}>
                                        <Icon name="plus" size={18} />
                                        Join to track it
                                    </Link>
                                    <Link href="/login" className={buttonClass('secondary', '', 'lg')}>
                                        Log in
                                    </Link>
                                </div>
                            )}
                        </div>
                    </div>
                </section>

                <div className="k-page grid gap-12 lg:grid-cols-[minmax(0,1fr)_300px]">
                    <div className="grid min-w-0 content-start gap-12">
                        {synopsis ? (
                            <section aria-labelledby="story">
                                <h2 id="story" className="k-eyebrow mb-3">
                                    Story
                                </h2>
                                <p className="m-0 max-w-[68ch] text-[17px] leading-relaxed text-pretty">{synopsis}</p>
                                {synopsis_url ? (
                                    <p className="mt-3 mb-0 text-xs text-subtle">
                                        From{' '}
                                        <a href={synopsis_url} className="k-link text-muted" rel="noreferrer">
                                            Wikipedia
                                        </a>
                                        , under CC BY-SA 4.0.
                                    </p>
                                ) : null}
                            </section>
                        ) : null}

                        {cast.length ? <Cast series={series} cast={cast} /> : null}

                        {places.length ? (
                            <section aria-labelledby="places" className="grid gap-4">
                                <div className="k-section-head mb-0">
                                    <h2 id="places">
                                        Places in the story{' '}
                                        <span className="font-jp text-[0.8em] font-normal text-muted">聖地巡礼</span>
                                    </h2>
                                    <span className="text-xs text-subtle">{places.length} from Wikidata</span>
                                </div>
                                <p className="m-0 max-w-[62ch] text-sm text-muted">
                                    Real places {series.title} is set in. Fans travel to them; in the Koma app you can
                                    stamp each one when you get there. Your phone works out the distance, and Koma never
                                    learns where you are.
                                </p>
                                <PlaceList places={places} />
                            </section>
                        ) : null}

                        {friends.length ? (
                            <section aria-labelledby="friends">
                                <h2 id="friends" className="k-eyebrow mb-3">
                                    People you follow who are watching
                                </h2>
                                <div className="flex flex-wrap gap-2">
                                    {friends.map((friend) => (
                                        <Link
                                            key={friend.id}
                                            href={`/@${friend.handle}`}
                                            className="flex items-center gap-2 rounded-full border border-line py-1 pr-3 pl-1 text-sm text-muted no-underline hover:border-line-strong hover:text-fg"
                                        >
                                            <Avatar src={friend.avatar_url} name={friend.name} size={26} />@
                                            {friend.handle}
                                        </Link>
                                    ))}
                                </div>
                            </section>
                        ) : null}

                        <Episodes series={series} episodes={episodes} entry={entry} seen={seen} />
                    </div>

                    <aside className="grid content-start gap-6">
                        <dl className="k-facts">
                            <Fact label="Format" value={formatName(series.format)} />
                            <Fact
                                label="Episodes"
                                value={series.episodes_count ? String(series.episodes_count) : null}
                            />
                            <Fact label="Length" value={minutes ? `${minutes} min` : null} />
                            <Fact label="Status" value={STATUS[series.status]} />
                            <Fact
                                label="Season"
                                value={[seasonName(series.season), series.year].filter(Boolean).join(' ') || null}
                            />
                            <Fact label="Studio" value={series.studio} />
                        </dl>
                        {tags.length ? (
                            <div className="grid gap-2">
                                <h2 className="k-eyebrow m-0">Tags</h2>
                                <div className="flex flex-wrap gap-1.5">
                                    {tags.map((tag) => (
                                        <span key={tag} className="k-badge">
                                            {tag}
                                        </span>
                                    ))}
                                </div>
                            </div>
                        ) : null}
                        {mal_id || synopsis_url ? (
                            <div className="grid gap-2">
                                <h2 className="k-eyebrow m-0">Elsewhere</h2>
                                {synopsis_url ? <ExternalLink href={synopsis_url} label="Wikipedia" /> : null}
                                {mal_id ? (
                                    <ExternalLink
                                        href={`https://myanimelist.net/anime/${mal_id}`}
                                        label="MyAnimeList"
                                    />
                                ) : null}
                            </div>
                        ) : null}
                    </aside>
                </div>

                {similar.length ? (
                    <Rail title="If you like this" className="mt-16">
                        {similar.map((item) => (
                            <SeriesTile key={item.id} series={item} />
                        ))}
                    </Rail>
                ) : null}
            </div>
        </AppLayout>
    );
}

/** The cast as big portraits: the leads first, as billed. */
function Cast({ series, cast }: { series: SeriesCard; cast: CharacterCard[] }) {
    const [all, setAll] = useState(false);
    const shown = all ? cast : cast.slice(0, 8);

    return (
        <section aria-labelledby="cast">
            <div className="k-section-head">
                <h2 id="cast">Characters</h2>
                <span className="text-xs text-subtle">{cast.length} from Wikidata</span>
            </div>
            <div className="grid grid-cols-2 gap-x-4 gap-y-6 sm:grid-cols-3 md:grid-cols-4">
                {shown.map((character) => (
                    <CharacterTile key={character.slug} character={character} colour={series.theme_colour} />
                ))}
            </div>
            {cast.length > shown.length ? (
                <button type="button" className={buttonClass('secondary', 'mt-6', 'sm')} onClick={() => setAll(true)}>
                    Show all {cast.length}
                </button>
            ) : null}
        </section>
    );
}

function Episodes({
    series,
    episodes,
    entry,
    seen,
}: {
    series: SeriesCard;
    episodes: EpisodeLine[];
    entry: WatchlistEntry | null;
    seen: (number: number) => boolean;
}) {
    const [all, setAll] = useState(false);
    const shown = all ? episodes : episodes.slice(0, 12);
    const watched = entry ? (entry.status === 'completed' ? episodes.length : entry.progress) : 0;

    return (
        <section aria-labelledby="episodes" className="grid gap-4">
            <div className="k-section-head mb-0">
                <h2 id="episodes">Episodes</h2>
                {entry ? (
                    <span className="text-xs text-subtle">
                        <span className="k-num">{watched}</span> of <span className="k-num">{episodes.length}</span>{' '}
                        watched
                    </span>
                ) : null}
            </div>
            {episodes.length > 1 ? <EpisodeStrip total={episodes.length} seen={watched} /> : null}
            <ol className="m-0 grid list-none grid-cols-[repeat(auto-fill,minmax(min(100%,220px),1fr))] gap-2 p-0">
                {shown.map((episode) => {
                    const generic = episode.title === `Episode ${episode.number}`;

                    return (
                        <li key={episode.number}>
                            <Link
                                href={`/series/${series.slug}/ep/${episode.number}`}
                                className="group flex h-full items-center gap-3 rounded-md border border-line bg-surface px-3 py-2.5 no-underline transition-colors hover:border-line-strong hover:bg-surface-2"
                            >
                                <span className="k-num w-9 shrink-0 text-sm font-semibold text-subtle group-hover:text-fg">
                                    {String(episode.number).padStart(2, '0')}
                                </span>
                                <span className="grid min-w-0 flex-1">
                                    <span className="truncate text-sm text-fg">
                                        {generic ? `Episode ${episode.number}` : episode.title}
                                    </span>
                                    <span className="text-xs text-subtle">{episode.aired ?? 'Not aired yet'}</span>
                                </span>
                                {seen(episode.number) ? (
                                    <span className="k-series-ink" aria-label="Watched">
                                        <Icon name="check" size={16} strokeWidth={2.4} />
                                    </span>
                                ) : null}
                            </Link>
                        </li>
                    );
                })}
            </ol>
            {episodes.length > shown.length ? (
                <button
                    type="button"
                    className={buttonClass('secondary', 'justify-self-start', 'sm')}
                    onClick={() => setAll(true)}
                >
                    Show all {episodes.length} episodes
                </button>
            ) : null}
        </section>
    );
}

function seasonName(season: string | null): string | null {
    return season ? season[0].toUpperCase() + season.slice(1) : null;
}
