import { Head, Link, router } from '@inertiajs/react';
import { Avatar, Backdrop, Button, Icon, Poster, buttonClass, formatName, seriesTheme } from '@koma/ui';

import { BirthdayTile, OshiPanel } from '@/components/Bonds';
import Rail from '@/components/Rail';
import SeriesTile from '@/components/SeriesTile';
import VerifiedBadge from '@/components/VerifiedBadge';
import AppLayout from '@/layouts/AppLayout';
import type { CharacterSpotlight, Featured, OshiCard, PersonSummary, Profile, SeriesCard } from '@/types';

interface Props {
    me: Profile;
    suggestions: PersonSummary[];
    continuing: { series: SeriesCard; progress: number }[];
    featured: Featured | null;
    popular: SeriesCard[];
    airing: SeriesCard[];
    top_rated: SeriesCard[];
    oshi: OshiCard | null;
    born_today: CharacterSpotlight[];
}

/** A fan's home: where they left off, today's spotlight, and what everyone is watching. */
export default function Home({
    me,
    suggestions,
    continuing,
    featured,
    popular,
    airing,
    top_rated,
    oshi,
    born_today,
}: Props) {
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

            {oshi ? (
                <section className="k-page mt-8">
                    <OshiPanel oshi={oshi} />
                </section>
            ) : null}

            {featured ? <Spotlight featured={featured} /> : null}

            {continuing.length ? (
                <Rail title="Continue watching" href={`/@${me.handle}/watchlist`} action="Watchlist" className="mt-12">
                    {continuing.map(({ series, progress }, index) => (
                        <SeriesTile key={series.id} series={series} progress={progress} eager={index < 4} />
                    ))}
                </Rail>
            ) : (
                <section className="k-page mt-12">
                    <div className="k-card flex flex-wrap items-center gap-4 p-5">
                        <span className="grid size-11 place-items-center rounded-full bg-accent-soft text-accent">
                            <Icon name="bookmark" size={20} />
                        </span>
                        <div className="grid flex-1 gap-0.5">
                            <b className="text-sm">Your watchlist is empty</b>
                            <span className="text-sm text-muted">
                                Add what you’re watching and Koma keeps your place, episode by episode.
                            </span>
                        </div>
                        <Link href="/series" className={buttonClass('primary', '', 'sm')}>
                            Find a series
                        </Link>
                    </div>
                </section>
            )}

            {born_today.length ? (
                <Rail
                    title={
                        <>
                            Born today{' '}
                            <span className="font-jp text-[0.8em] font-normal text-muted">お誕生日おめでとう</span>
                        </>
                    }
                    className="mt-14"
                >
                    {born_today.map((character) => (
                        <BirthdayTile key={character.slug} character={character} />
                    ))}
                </Rail>
            ) : null}

            {airing.length ? (
                <Rail title="Airing now" href="/series?status=airing" className="mt-14">
                    {airing.map((series) => (
                        <SeriesTile key={series.id} series={series} />
                    ))}
                </Rail>
            ) : null}

            {popular.length ? (
                <Rail title="Popular on Koma" href="/series" className="mt-14">
                    {popular.map((series) => (
                        <SeriesTile key={series.id} series={series} />
                    ))}
                </Rail>
            ) : null}

            {top_rated.length ? (
                <Rail title="Highest rated" className="mt-14">
                    {top_rated.map((series) => (
                        <SeriesTile key={series.id} series={series} />
                    ))}
                </Rail>
            ) : null}

            {suggestions.length ? (
                <section className="k-page mt-16">
                    <div className="k-section-head">
                        <h2>People to follow</h2>
                        <span className="text-xs text-subtle">Your feed fills in with posts in milestone 3</span>
                    </div>
                    <ul className="m-0 grid list-none gap-3 p-0 sm:grid-cols-2 lg:grid-cols-3">
                        {suggestions.map((person) => (
                            <li key={person.id} className="k-card flex items-center gap-3 p-3">
                                <Link
                                    href={`/@${person.handle}`}
                                    className="flex min-w-0 flex-1 items-center gap-3 no-underline"
                                >
                                    <Avatar src={person.avatar_url} name={person.name} size={44} />
                                    <span className="grid min-w-0">
                                        <span className="flex items-center gap-1 text-sm font-semibold text-fg">
                                            <span className="truncate">{person.name}</span>
                                            {person.verified ? <VerifiedBadge /> : null}
                                        </span>
                                        <span className="truncate text-sm text-subtle">@{person.handle}</span>
                                    </span>
                                </Link>
                                <Button
                                    size="sm"
                                    onClick={() =>
                                        router.post(`/@${person.handle}/follow`, {}, { preserveScroll: true })
                                    }
                                >
                                    Follow
                                </Button>
                            </li>
                        ))}
                    </ul>
                </section>
            ) : null}
        </AppLayout>
    );
}

/** Today's featured series as a wide banner in its own colour. */
function Spotlight({ featured }: { featured: Featured }) {
    const { series } = featured;

    return (
        <section className="k-page mt-8">
            <div
                className="k-themed relative isolate overflow-hidden rounded-[var(--k-r-xl)] border border-line"
                style={seriesTheme(series.theme_colour)}
            >
                <Backdrop src={series.cover_url} />
                <div className="grid gap-6 p-5 sm:grid-cols-[150px_1fr] sm:p-8 md:grid-cols-[180px_1fr]">
                    <Link
                        href={`/series/${series.slug}`}
                        className="w-32 no-underline sm:w-full"
                        tabIndex={-1}
                        aria-hidden="true"
                    >
                        <Poster
                            id={series.id}
                            title={series.title}
                            native={series.title_native}
                            src={series.cover_url}
                            colour={series.theme_colour}
                            className="shadow-[var(--k-shadow-2)]"
                            eager
                        />
                    </Link>
                    <div className="grid content-end gap-3">
                        <p className="k-eyebrow k-series-ink m-0">Featured today</p>
                        <h2 className="m-0 text-[clamp(26px,3.6vw,40px)] leading-tight font-semibold tracking-[-0.03em]">
                            <Link href={`/series/${series.slug}`} className="text-fg no-underline">
                                {series.title}
                            </Link>
                        </h2>
                        <p className="m-0 text-sm text-subtle">
                            {[
                                formatName(series.format),
                                series.year,
                                series.studio,
                                `${series.episodes_count} episodes`,
                            ]
                                .filter(Boolean)
                                .join(' · ')}
                        </p>
                        {featured.synopsis ? (
                            <p className="k-clamp-3 m-0 max-w-[64ch] text-muted">{featured.synopsis}</p>
                        ) : null}
                        <div className="mt-1 flex flex-wrap gap-2">
                            <Link href={`/series/${series.slug}`} className={buttonClass('primary')}>
                                Open the series
                            </Link>
                        </div>
                    </div>
                </div>
            </div>
        </section>
    );
}
