import { Head, Link } from '@inertiajs/react';
import { Backdrop, Icon, Kanji, Portrait, seriesTheme } from '@koma/ui';
import type { CSSProperties } from 'react';

import AppShell from '../../components/AppShell';
import { BirthdayBand, OshiAction } from '../../components/Bonds';
import CharacterTile from '../../components/CharacterTile';
import { ExternalLink, Fact, WikipediaCredit } from '../../components/Facts';
import Rail from '../../components/Rail';
import SeriesTile from '../../components/SeriesTile';
import type { Bonds, CharacterCard, CharacterDetail, SeriesCard } from '../../types';

/** Longer native names would set too small to read as an outline, so they go without one. */
const KANJI_MAX = 8;

/**
 * A character, given the room a title card gives them: the portrait large, their native name set
 * huge and vertical beside it, and the page in the colour of the series they are best known from.
 */
export default function Show({
    character,
    appearances,
    costars,
    bonds,
}: {
    character: CharacterDetail;
    appearances: SeriesCard[];
    costars: CharacterCard[];
    bonds: Bonds;
}) {
    const home = appearances[0];
    const colour = home?.theme_colour;
    const paragraphs = (character.biography ?? '').split(/\n+/).filter((paragraph) => paragraph.trim() !== '');
    const summary = character.summary ? character.summary[0].toUpperCase() + character.summary.slice(1) : null;
    const glyphs = Array.from((character.name_native ?? '').replace(/\s/g, '')).length;
    const kanji = glyphs > 0 && glyphs <= KANJI_MAX;

    return (
        <AppShell title={character.name} back={home ? `/series/${home.slug}` : '/series'} immersive>
            <Head title={`${character.name}${home ? ` · ${home.title}` : ''}`} />

            <div className="themed-page k-themed" style={seriesTheme(colour)}>
                <section className="hero hero--character" aria-labelledby="character-name">
                    <Backdrop src={character.image_url ?? home?.cover_url} />

                    <div
                        className={kanji ? 'showcase' : 'showcase showcase--solo'}
                        style={kanji ? ({ '--glyphs': glyphs } as CSSProperties) : undefined}
                    >
                        <Portrait
                            name={character.name}
                            native={character.name_native}
                            src={character.image_url}
                            colour={colour}
                            className="showcase__portrait"
                            eager
                        />
                        {kanji ? <Kanji className="showcase__kanji">{character.name_native}</Kanji> : null}
                    </div>

                    <div className="hero__titles">
                        {home ? (
                            <Link href={`/series/${home.slug}`} className="back-link">
                                <Icon name="chevronLeft" size={15} />
                                {home.title}
                            </Link>
                        ) : null}
                        <p className="k-eyebrow">{['Character', character.kind].filter(Boolean).join(' · ')}</p>
                        <h1 id="character-name" className="character-name">
                            {character.name}
                        </h1>
                        {character.name_native ? (
                            <p className="character-native k-series-ink" lang="ja">
                                {character.name_native}
                            </p>
                        ) : null}
                    </div>

                    {summary ? <p className="lede">{summary}</p> : null}

                    <OshiAction character={character} bonds={bonds} />

                    <dl className="k-facts">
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
                </section>

                <BirthdayBand character={character} bonds={bonds} />

                <section className="section" aria-labelledby="biography">
                    <h2 id="biography" className="k-eyebrow">
                        Biography
                    </h2>
                    {paragraphs.length ? (
                        <>
                            <div className="prose">
                                {paragraphs.map((paragraph, index) => (
                                    <p key={index}>{paragraph}</p>
                                ))}
                            </div>
                            {character.biography_url ? <WikipediaCredit href={character.biography_url} /> : null}
                        </>
                    ) : (
                        <p className="quiet">
                            No English Wikipedia article covers {character.name} yet, so there is no biography to show.
                            The facts above come from Wikidata, which anyone can improve.
                        </p>
                    )}
                </section>

                {appearances.length ? (
                    <Rail title="Appears in">
                        {appearances.map((series, index) => (
                            <SeriesTile key={series.id} series={series} eager={index < 2} />
                        ))}
                    </Rail>
                ) : null}

                {costars.length && home ? (
                    <Rail title={`Also in ${home.title}`} href={`/series/${home.slug}`} action="Series" item="136px">
                        {costars.map((costar) => (
                            <CharacterTile key={costar.slug} character={costar} colour={colour} />
                        ))}
                    </Rail>
                ) : null}

                {character.biography_url || character.wikidata_url ? (
                    <section className="section" aria-labelledby="sources">
                        <h2 id="sources" className="k-eyebrow">
                            Sources
                        </h2>
                        <div className="outlinks">
                            {character.biography_url ? (
                                <ExternalLink href={character.biography_url} label="Wikipedia" />
                            ) : null}
                            {character.wikidata_url ? <ExternalLink href={character.wikidata_url} label="Wikidata" /> : null}
                        </div>
                    </section>
                ) : null}
            </div>
        </AppShell>
    );
}
