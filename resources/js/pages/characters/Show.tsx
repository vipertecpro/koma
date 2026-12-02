import { Head, Link, usePage } from '@inertiajs/react';
import { Backdrop, Icon, Kanji, Portrait, seriesTheme } from '@koma/ui';

import { BirthdayBand, OshiButton, OshiCount } from '@/components/Bonds';
import CharacterTile from '@/components/CharacterTile';
import { ExternalLink, Fact } from '@/components/Facts';
import Rail from '@/components/Rail';
import SeriesTile from '@/components/SeriesTile';
import AppLayout from '@/layouts/AppLayout';
import type { Bonds, CharacterCard, CharacterDetail, SeriesCard, SharedProps } from '@/types';

interface Props {
    character: CharacterDetail;
    appearances: SeriesCard[];
    costars: CharacterCard[];
    bonds: Bonds;
}

/**
 * A character, given the room a title card gives them: the portrait large, their native name set
 * huge behind it, and the page in the colour of the series they are best known from.
 */
export default function Show({ character, appearances, costars, bonds }: Props) {
    const { auth } = usePage<SharedProps>().props;
    const signedIn = auth.user !== null;
    const home = appearances[0];
    const colour = home?.theme_colour;
    const paragraphs = (character.biography ?? '').split(/\n+/).filter(Boolean);
    const summary = character.summary ? character.summary[0].toUpperCase() + character.summary.slice(1) : null;

    return (
        <AppLayout>
            <Head title={`${character.name}${home ? ` · ${home.title}` : ''}`} />
            <div className="k-themed" style={seriesTheme(colour)}>
                <section className="relative isolate overflow-hidden">
                    <Backdrop src={character.image_url ?? home?.cover_url} />
                    <div className="k-page grid items-end gap-8 pt-6 pb-12 md:grid-cols-[minmax(0,1fr)_minmax(300px,420px)] md:gap-14 md:pt-14 md:pb-16">
                        <div className="relative isolate w-full max-w-[340px] justify-self-center md:order-2 md:max-w-none">
                            {character.name_native ? (
                                <Kanji className="absolute top-[-4%] right-[-18%] -z-10 hidden md:block">
                                    {character.name_native}
                                </Kanji>
                            ) : null}
                            <Portrait
                                name={character.name}
                                native={character.name_native}
                                src={character.image_url}
                                colour={colour}
                                className="rounded-[var(--k-r-xl)] shadow-[var(--k-shadow-pop)]"
                                eager
                            />
                        </div>

                        <div className="grid min-w-0 content-end gap-5 md:order-1">
                            {home ? (
                                <Link
                                    href={`/series/${home.slug}`}
                                    className="inline-flex items-center gap-1.5 justify-self-start text-sm text-muted no-underline hover:text-fg"
                                >
                                    <Icon name="chevronLeft" size={15} />
                                    {home.title}
                                </Link>
                            ) : null}
                            <div className="grid gap-3">
                                <p className="k-eyebrow m-0">
                                    {['Character', character.kind].filter(Boolean).join(' · ')}
                                </p>
                                <h1 className="m-0 text-[clamp(40px,7vw,88px)] leading-[0.98] font-semibold tracking-[-0.045em] text-balance">
                                    {character.name}
                                </h1>
                                {character.name_native ? (
                                    <p className="k-series-ink m-0 font-mincho text-[clamp(22px,2.6vw,30px)] font-semibold">
                                        {character.name_native}
                                    </p>
                                ) : null}
                            </div>
                            {summary ? <p className="m-0 max-w-[56ch] text-lg text-muted">{summary}</p> : null}
                            <div className="flex flex-wrap items-center gap-x-5 gap-y-3">
                                <OshiButton character={character} bonds={bonds} signedIn={signedIn} />
                                <OshiCount count={bonds.oshi_count} />
                            </div>
                            <dl className="k-facts max-w-2xl">
                                <Fact label="Gender" value={character.gender} />
                                <Fact label="Kind" value={character.kind} />
                                <Fact label="Affiliation" value={character.affiliation} />
                                <Fact label="Appears in" value={`${character.series_count} series`} />
                                <Fact
                                    label="Birthday"
                                    value={
                                        bonds.birthday
                                            ? bonds.birthday.today
                                                ? `${bonds.birthday.label} · today`
                                                : `${bonds.birthday.label} · in ${bonds.birthday.days_until} ${bonds.birthday.days_until === 1 ? 'day' : 'days'}`
                                            : null
                                    }
                                />
                                <Fact label="Voiced by" value={character.voices.join(', ')} wide />
                            </dl>
                        </div>
                    </div>
                </section>

                {bonds.birthday?.today ? (
                    <div className="k-page mb-14">
                        <BirthdayBand character={character} bonds={bonds} signedIn={signedIn} />
                    </div>
                ) : null}

                <div className="k-page grid gap-12 lg:grid-cols-[minmax(0,1fr)_300px]">
                    <section aria-labelledby="biography" className="min-w-0">
                        <h2 id="biography" className="k-eyebrow mb-3">
                            Biography
                        </h2>
                        {paragraphs.length ? (
                            <>
                                <div className="grid max-w-[68ch] gap-4 text-[17px] leading-relaxed text-pretty">
                                    {paragraphs.map((paragraph) => (
                                        <p key={paragraph.slice(0, 40)} className="m-0">
                                            {paragraph}
                                        </p>
                                    ))}
                                </div>
                                {character.biography_url ? (
                                    <p className="mt-4 mb-0 text-xs text-subtle">
                                        From{' '}
                                        <a
                                            href={character.biography_url}
                                            rel="noreferrer"
                                            className="k-link text-muted"
                                        >
                                            Wikipedia
                                        </a>
                                        , under CC BY-SA 4.0.
                                    </p>
                                ) : null}
                            </>
                        ) : (
                            <p className="m-0 max-w-[60ch] text-muted">
                                No English Wikipedia article covers {character.name} yet, so there is no biography to
                                show. Their facts above come from Wikidata, which anyone can improve.
                            </p>
                        )}
                    </section>

                    <aside className="grid content-start gap-2">
                        <h2 className="k-eyebrow m-0 mb-1">Sources</h2>
                        {character.biography_url ? (
                            <ExternalLink href={character.biography_url} label="Wikipedia" />
                        ) : null}
                        {character.wikidata_url ? (
                            <ExternalLink href={character.wikidata_url} label="Wikidata" />
                        ) : null}
                    </aside>
                </div>

                {appearances.length ? (
                    <Rail title="Appears in" className="mt-16">
                        {appearances.map((series) => (
                            <SeriesTile key={series.id} series={series} />
                        ))}
                    </Rail>
                ) : null}

                {costars.length && home ? (
                    <Rail
                        title={`Also in ${home.title}`}
                        href={`/series/${home.slug}`}
                        action="Series"
                        className="mt-14"
                    >
                        {costars.map((costar) => (
                            <CharacterTile key={costar.slug} character={costar} colour={colour} />
                        ))}
                    </Rail>
                ) : null}
            </div>
        </AppLayout>
    );
}
