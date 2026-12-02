import { Link, router } from '@inertiajs/react';
import { Button, Hanko, Icon, Petals, Portrait, buttonClass, formatCount, seriesTheme } from '@koma/ui';
import { useState } from 'react';

import type { Bonds, CharacterCard, CharacterSpotlight, OshiCard, PlaceLine } from '@/types';

const firstName = (name: string) => name.split(/\s+/)[0] ?? name;

/**
 * 推しにする: make the character the fan's oshi, the one they hold dearest. A fan has one at a
 * time, so choosing someone new quietly lets the last one go.
 */
export function OshiButton({
    character,
    bonds,
    signedIn,
}: {
    character: CharacterCard;
    bonds: Bonds;
    signedIn: boolean;
}) {
    const [busy, setBusy] = useState(false);
    const path = `/characters/${character.slug}/oshi`;
    const options = { preserveScroll: true, onStart: () => setBusy(true), onFinish: () => setBusy(false) };

    if (!signedIn) {
        return (
            <Link href="/join" className={buttonClass('primary', undefined, 'lg')}>
                <Icon name="heart" size={17} />
                Make {firstName(character.name)} your 推し
            </Link>
        );
    }

    if (bonds.is_oshi) {
        return (
            <div className="flex flex-wrap items-center gap-3">
                <span className="inline-flex items-center gap-3">
                    <Hanko glyph="推" size={46} label="Your 推し" />
                    <span className="grid leading-tight">
                        <b className="text-[15px]">Your 推し</b>
                        {bonds.oshi_since ? (
                            <span className="text-[13px] text-muted">since {bonds.oshi_since}</span>
                        ) : null}
                    </span>
                </span>
                <Button variant="ghost" size="sm" disabled={busy} onClick={() => router.delete(path, options)}>
                    Let go
                </Button>
            </div>
        );
    }

    return (
        <Button variant="primary" size="lg" disabled={busy} onClick={() => router.put(path, {}, options)}>
            <Icon name="heart" size={17} />
            Make {firstName(character.name)} your 推し
        </Button>
    );
}

/** How many fans hold the character dearest, in a line. */
export function OshiCount({ count }: { count: number }) {
    if (count === 0) {
        return <span className="text-sm text-muted">No one's 推し yet. Be the first.</span>;
    }

    return (
        <span className="text-sm text-muted">
            推し of <b className="font-semibold text-fg tabular-nums">{formatCount(count)}</b>{' '}
            {count === 1 ? 'fan' : 'fans'}
        </span>
    );
}

/**
 * The character's birthday, on the day: お誕生日おめでとう, petals in the series' colour, and a
 * wish fans can send once a year. Every wish is counted, so fans see they aren't celebrating alone.
 */
export function BirthdayBand({
    character,
    bonds,
    signedIn,
}: {
    character: CharacterCard;
    bonds: Bonds;
    signedIn: boolean;
}) {
    const [busy, setBusy] = useState(false);
    if (!bonds.birthday?.today || !bonds.wishes) {
        return null;
    }
    const { count, mine } = bonds.wishes;
    const name = firstName(character.name);

    function wish() {
        router.post(
            `/characters/${character.slug}/wishes`,
            {},
            { preserveScroll: true, onStart: () => setBusy(true), onFinish: () => setBusy(false) },
        );
    }

    return (
        <section className="k-birthday" aria-labelledby="birthday-title">
            <Petals />
            <p className="k-eyebrow m-0">Today · {bonds.birthday.label}</p>
            <h2 id="birthday-title" className="k-birthday__greeting" lang="ja">
                お誕生日おめでとう
            </h2>
            <p className="k-birthday__line">
                It's {name}'s birthday.{' '}
                {count > 0 ? (
                    <>
                        <b className="text-fg tabular-nums">{formatCount(count)}</b>{' '}
                        {count === 1 ? 'fan has' : 'fans have'} wished {name} a happy birthday so far.
                    </>
                ) : (
                    <>Be the first to wish {name} a happy birthday.</>
                )}
            </p>
            <div className="k-birthday__actions">
                {mine ? (
                    <span className="inline-flex items-center gap-3">
                        <Hanko glyph="祝" size={42} label="Wished" fresh />
                        <span className="text-sm text-muted">You wished {name} a happy birthday this year.</span>
                    </span>
                ) : signedIn ? (
                    <Button variant="primary" disabled={busy} onClick={wish}>
                        <Icon name="sparkle" size={16} />
                        Wish {name} a happy birthday
                    </Button>
                ) : (
                    <Link href="/join" className={buttonClass('primary')}>
                        Join to wish {name} a happy birthday
                    </Link>
                )}
            </div>
        </section>
    );
}

/** A character in the "Born today" rail: their portrait in their series' colour, and the series. */
export function BirthdayTile({ character }: { character: CharacterSpotlight }) {
    const colour = character.series?.theme_colour;

    return (
        <Link
            href={`/characters/${character.slug}`}
            className="group k-themed grid content-start gap-2.5 no-underline"
            style={seriesTheme(colour)}
        >
            <span className="relative block">
                <Portrait
                    name={character.name}
                    native={character.name_native}
                    src={character.image_url}
                    colour={colour}
                />
                <Hanko
                    glyph="祝"
                    size={34}
                    className="absolute top-2 right-2 bg-[color-mix(in_oklab,var(--k-bg)_55%,transparent)]"
                />
            </span>
            <span className="grid gap-0.5">
                <span className="k-clamp-2 text-sm leading-snug font-medium text-fg">{character.name}</span>
                {character.series ? (
                    <span className="truncate text-xs text-subtle">{character.series.title}</span>
                ) : null}
            </span>
        </Link>
    );
}

/**
 * The fan's 推し at the top of their home: who, since when, and the days until their birthday,
 * counting down. On the day it becomes a celebration.
 */
export function OshiPanel({ oshi }: { oshi: OshiCard }) {
    const { character, birthday } = oshi;
    const colour = character.series?.theme_colour;
    const name = firstName(character.name);

    return (
        <section
            className="k-themed k-birthday grid-cols-[96px_minmax(0,1fr)] items-center sm:grid-cols-[120px_minmax(0,1fr)]"
            style={seriesTheme(colour)}
            aria-labelledby="oshi-title"
        >
            {birthday?.today ? <Petals /> : null}
            <Link href={`/characters/${character.slug}`} tabIndex={-1} aria-hidden="true" className="relative">
                <Portrait
                    name={character.name}
                    native={character.name_native}
                    src={character.image_url}
                    colour={colour}
                    className="rounded-[var(--k-r-lg)]"
                    eager
                />
                <Hanko glyph="推" size={34} className="absolute -right-2 -bottom-2 bg-[var(--k-surface)]" />
            </Link>
            <div className="grid min-w-0 gap-1.5">
                <p className="k-eyebrow m-0">Your 推し{oshi.since ? ` · since ${oshi.since}` : ''}</p>
                <h2
                    id="oshi-title"
                    className="m-0 truncate text-[clamp(22px,3vw,30px)] leading-tight font-semibold tracking-[-0.03em]"
                >
                    <Link href={`/characters/${character.slug}`} className="text-fg no-underline hover:underline">
                        {character.name}
                    </Link>
                </h2>
                {character.series ? <p className="m-0 truncate text-sm text-muted">{character.series.title}</p> : null}
                {birthday ? (
                    birthday.today ? (
                        <p className="k-series-ink m-0 mt-1 font-mincho text-lg font-semibold" lang="ja">
                            お誕生日おめでとう!{' '}
                            <span className="font-sans text-sm font-normal text-muted">
                                {oshi.wished
                                    ? `You wished ${name} a happy birthday.`
                                    : `It's ${name}'s birthday today.`}
                            </span>
                        </p>
                    ) : (
                        <p className="m-0 mt-1 text-sm text-muted">
                            <b className="k-series-ink text-lg font-semibold tabular-nums">{birthday.days_until}</b>{' '}
                            {birthday.days_until === 1 ? 'day' : 'days'} until {name}'s birthday · {birthday.label}
                        </p>
                    )
                ) : (
                    <p className="m-0 mt-1 text-sm text-subtle">
                        Nobody has recorded {character.name}'s birthday on Wikidata yet.
                    </p>
                )}
            </div>
        </section>
    );
}

/**
 * 聖地巡礼: the real places the story is set in. Each one links to OpenStreetMap; the app works
 * out how far away each one is on the phone, and lets fans stamp the ones they reach.
 */
export function PlaceList({ places }: { places: PlaceLine[] }) {
    return (
        <ul className="m-0 grid list-none gap-px overflow-hidden rounded-[var(--k-r-lg)] border border-line bg-line p-0 sm:grid-cols-2">
            {places.map((place) => (
                <li key={place.id} className="bg-surface">
                    <a
                        href={`https://www.openstreetmap.org/?mlat=${place.latitude}&mlon=${place.longitude}#map=15/${place.latitude}/${place.longitude}`}
                        target="_blank"
                        rel="noopener noreferrer"
                        className="grid grid-cols-[auto_minmax(0,1fr)_auto] items-center gap-3.5 px-4 py-3 text-fg no-underline hover:bg-surface-2"
                    >
                        {place.stamped ? (
                            <Hanko
                                glyph={place.name_native ?? place.name}
                                size={38}
                                square
                                label="You stamped this place"
                            />
                        ) : (
                            <span className="grid size-[38px] place-items-center rounded-[var(--k-r)] border border-dashed border-line-strong text-subtle">
                                <Icon name="mapPin" size={17} />
                            </span>
                        )}
                        <span className="grid min-w-0 gap-0.5">
                            <span className="truncate text-[15px] font-medium">{place.name}</span>
                            <span className="truncate text-xs text-subtle">
                                {place.name_native ? <span className="font-jp">{place.name_native} · </span> : null}
                                {place.stamps_count > 0
                                    ? `${formatCount(place.stamps_count)} ${place.stamps_count === 1 ? 'pilgrim has' : 'pilgrims have'} stamped it`
                                    : 'No pilgrims yet'}
                            </span>
                        </span>
                        <Icon name="external" size={15} className="text-subtle" />
                    </a>
                </li>
            ))}
        </ul>
    );
}
