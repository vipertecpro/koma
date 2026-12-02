import { Head, Link } from '@inertiajs/react';
import { Backdrop, Button, EpisodeStrip, Icon, Kanji, Poster, formatCount, formatName, seriesTheme } from '@koma/ui';
import { useState } from 'react';

import AppShell from '../../components/AppShell';
import { Pilgrimage } from '../../components/Bonds';
import CharacterTile from '../../components/CharacterTile';
import { Fact, WikipediaCredit } from '../../components/Facts';
import Rail from '../../components/Rail';
import WatchlistControl from '../../components/WatchlistControl';
import type { EpisodeLine, SeriesCard, SeriesDetail, WatchlistEntry } from '../../types';

const STATUS: Record<SeriesCard['status'], string> = {
    airing: 'Airing now',
    finished: 'Finished',
    upcoming: 'Upcoming',
};

/**
 * A series takes on its own colour: the hero washes in its key art under the header, the native
 * title is set large behind it, and the actions, progress and cast below pick up the same hue.
 */
export default function Show({
    series,
    synopsis,
    synopsis_url,
    tags,
    cast,
    episodes,
    entry,
    covered,
    places,
}: SeriesDetail) {
    const minutes = episodes[0]?.duration_minutes;
    const season = [series.season, series.year].filter(Boolean).join(' ');

    return (
        <AppShell title={series.title} back="/series" immersive>
            <Head title={series.title} />

            <div className="themed-page k-themed" style={seriesTheme(series.theme_colour)}>
                <section className="hero" aria-labelledby="series-title">
                    <Backdrop src={series.cover_url}>
                        {series.title_native ? <Kanji className="hero__kanji">{series.title_native}</Kanji> : null}
                    </Backdrop>

                    <Poster
                        id={series.id}
                        title={series.title}
                        native={series.title_native}
                        src={series.cover_url}
                        colour={series.theme_colour}
                        className="hero__poster"
                        eager
                    />

                    <div className="hero__titles">
                        <p className="k-eyebrow">
                            {[formatName(series.format), season, series.studio].filter(Boolean).join(' · ')}
                        </p>
                        <h1 id="series-title" className="hero__title">
                            {series.title}
                        </h1>
                        {series.title_romaji && series.title_romaji !== series.title ? (
                            <p className="hero__romaji">{series.title_romaji}</p>
                        ) : null}
                        {series.title_native ? (
                            <p className="hero__native k-series-ink" lang="ja">
                                {series.title_native}
                            </p>
                        ) : null}
                    </div>

                    <ul className="chips" aria-label="About this series">
                        <li className={series.status === 'airing' ? 'k-chip k-chip--airing' : 'k-chip'}>
                            {STATUS[series.status]}
                        </li>
                        {series.score ? (
                            <li className="k-chip" aria-label={`Scored ${series.score.toFixed(2)} out of 10`}>
                                <span className="k-score">
                                    <Icon name="star" size={12} strokeWidth={2.2} />
                                    {series.score.toFixed(2)}
                                </span>
                            </li>
                        ) : null}
                        {series.genres.map((genre) => (
                            <li key={genre} className="k-chip">
                                {genre}
                            </li>
                        ))}
                    </ul>

                    <p className="hero__fans">
                        <b className="k-num">{formatCount(series.watchers_count)}</b>{' '}
                        {series.watchers_count === 1 ? 'fan has' : 'fans have'} it on their watchlist
                    </p>

                    <WatchlistControl series={series} entry={entry} />
                </section>

                {synopsis ? <Story synopsis={synopsis} url={synopsis_url} /> : null}

                {cast.length ? (
                    <Rail title="Characters" aside={`${cast.length} from Wikidata`} item="136px">
                        {cast.map((character) => (
                            <CharacterTile key={character.slug} character={character} colour={series.theme_colour} />
                        ))}
                    </Rail>
                ) : null}

                <Episodes series={series} episodes={episodes} entry={entry} covered={covered} />

                {places.length ? <Pilgrimage places={places} /> : null}

                <section className="section" aria-labelledby="details">
                    <h2 id="details" className="k-eyebrow">
                        Details
                    </h2>
                    <dl className="k-facts">
                        <Fact label="Format" value={formatName(series.format)} />
                        <Fact label="Episodes" value={series.episodes_count ? String(series.episodes_count) : null} />
                        <Fact label="Length" value={minutes ? `${minutes} min` : null} />
                        <Fact label="Status" value={STATUS[series.status]} />
                        <Fact label="Season" value={season || null} />
                        <Fact label="Studio" value={series.studio} />
                    </dl>
                    {tags.length ? (
                        <ul className="tags" aria-label="Tags">
                            {tags.map((tag) => (
                                <li key={tag} className="k-badge">
                                    {tag}
                                </li>
                            ))}
                        </ul>
                    ) : null}
                </section>
            </div>
        </AppShell>
    );
}

/** The synopsis, folded to a few lines when it is long, with the credit when it came from Wikipedia. */
function Story({ synopsis, url }: { synopsis: string; url: string | null }) {
    const long = synopsis.length > 320;
    const [open, setOpen] = useState(!long);

    return (
        <section className="section" aria-labelledby="story">
            <h2 id="story" className="k-eyebrow">
                Story
            </h2>
            <p className={open ? 'prose' : 'prose k-clamp-6'}>{synopsis}</p>
            {long ? (
                <button type="button" className="more-toggle" aria-expanded={open} onClick={() => setOpen(!open)}>
                    {open ? 'Show less' : 'Read more'}
                    <Icon name="chevronDown" size={15} className={open ? 'is-flipped' : undefined} />
                </button>
            ) : null}
            {url ? <WikipediaCredit href={url} /> : null}
        </section>
    );
}

function Episodes({
    series,
    episodes,
    entry,
    covered,
}: {
    series: SeriesCard;
    episodes: EpisodeLine[];
    entry: WatchlistEntry | null;
    covered: number[];
}) {
    const [all, setAll] = useState(false);
    const shown = all ? episodes : episodes.slice(0, 24);
    const watched = entry ? (entry.status === 'completed' ? episodes.length : entry.progress) : 0;

    return (
        <section className="section" aria-labelledby="episodes">
            <div className="k-section-head">
                <h2 id="episodes">Episodes</h2>
                {entry ? (
                    <span className="rail__aside">
                        <span className="k-num">{watched}</span> of <span className="k-num">{episodes.length}</span>{' '}
                        watched
                    </span>
                ) : null}
            </div>

            {entry && episodes.length > 1 ? <EpisodeStrip total={episodes.length} seen={watched} /> : null}

            {episodes.length ? (
                <ol className="list">
                    {shown.map((episode) => {
                        const seen = episode.number <= watched;
                        const shielded = !seen && covered.includes(episode.number);

                        return (
                            <li key={episode.number}>
                                <Link
                                    href={`/series/${series.slug}/episodes/${episode.number}`}
                                    className="list__row episode"
                                    data-watched={seen}
                                >
                                    <span className="episode__number k-num">
                                        {String(episode.number).padStart(2, '0')}
                                    </span>
                                    <span className="list__text">
                                        <span className="list__title">{episode.title}</span>
                                        <span className="list__meta">
                                            {[episode.aired ?? 'Not aired yet', `${episode.duration_minutes} min`].join(
                                                ' · ',
                                            )}
                                        </span>
                                    </span>
                                    {seen ? (
                                        <span className="episode__state k-series-ink">
                                            <Icon name="check" size={17} strokeWidth={2.4} />
                                            <span className="sr-only">Watched</span>
                                        </span>
                                    ) : shielded ? (
                                        <span className="episode__state episode__state--shielded">
                                            <Icon name="shield" size={14} />
                                            Shielded
                                        </span>
                                    ) : (
                                        <Icon name="chevronRight" size={16} className="list__chevron" />
                                    )}
                                </Link>
                            </li>
                        );
                    })}
                </ol>
            ) : (
                <p className="quiet">No episodes listed yet.</p>
            )}

            {episodes.length > shown.length ? (
                <Button className="k-button--block" onClick={() => setAll(true)}>
                    Show all {episodes.length} episodes
                </Button>
            ) : null}
        </section>
    );
}
