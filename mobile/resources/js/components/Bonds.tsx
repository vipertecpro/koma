import { Link, router, usePage } from '@inertiajs/react';
import { Button, Hanko, Icon, Petals, Portrait, formatCount, seriesTheme } from '@koma/ui';
import { useMemo, useState } from 'react';

import { LOCATION_RECEIVED, askPosition, distance, formatDistance, useNativeEvent } from '../native';
import type { Fix } from '../native';
import type { Bonds, CharacterCard, CharacterSpotlight, OshiCard, PlaceLine, SharedProps } from '../types';

/** Close enough to stamp a place: about ten minutes' walk. */
const STAMP_RANGE = 1000;

const firstName = (name: string) => name.split(/\s+/)[0] ?? name;

/** 推しにする: make the character the fan's 推し. One at a time, so a new one lets the last go. */
export function OshiAction({ character, bonds }: { character: CharacterCard; bonds: Bonds }) {
    const [busy, setBusy] = useState(false);
    const path = `/characters/${character.slug}/oshi`;
    const options = { preserveScroll: true, onStart: () => setBusy(true), onFinish: () => setBusy(false) };

    return (
        <div className="oshi">
            {bonds.is_oshi ? (
                <div className="oshi__mine">
                    <Hanko glyph="推" size={46} label="Your 推し" fresh />
                    <span className="oshi__text">
                        <b>Your 推し</b>
                        <span>
                            {bonds.oshi_since ? `Since ${bonds.oshi_since}. ` : null}
                            {bonds.birthday ? `Koma reminds you on ${bonds.birthday.label}.` : null}
                        </span>
                    </span>
                    <Button variant="ghost" size="sm" disabled={busy} onClick={() => router.delete(path, options)}>
                        Let go
                    </Button>
                </div>
            ) : (
                <Button
                    variant="primary"
                    className="k-button--block"
                    disabled={busy}
                    onClick={() => router.put(path, {}, options)}
                >
                    <Icon name="heart" size={18} />
                    Make {firstName(character.name)} your 推し
                </Button>
            )}
            <p className="oshi__count">
                {bonds.oshi_count === 0 ? (
                    'No one’s 推し yet.'
                ) : (
                    <>
                        推し of <b className="k-num">{formatCount(bonds.oshi_count)}</b>{' '}
                        {bonds.oshi_count === 1 ? 'fan' : 'fans'}
                    </>
                )}
            </p>
        </div>
    );
}

/**
 * On the character's birthday: お誕生日おめでとう, petals in the series' colour, and a wish the fan
 * can send once a year. The count shows they aren't celebrating alone.
 */
export function BirthdayBand({ character, bonds }: { character: CharacterCard; bonds: Bonds }) {
    const [busy, setBusy] = useState(false);
    if (!bonds.birthday?.today || !bonds.wishes) {
        return null;
    }
    const { count, mine } = bonds.wishes;
    const name = firstName(character.name);

    return (
        <section className="k-birthday birthday" aria-labelledby="birthday-title">
            <Petals />
            <p className="k-eyebrow">Today · {bonds.birthday.label}</p>
            <h2 id="birthday-title" className="k-birthday__greeting" lang="ja">
                お誕生日おめでとう
            </h2>
            <p className="k-birthday__line">
                It’s {name}’s birthday.{' '}
                {count > 0
                    ? `${formatCount(count)} ${count === 1 ? 'fan has' : 'fans have'} wished ${name} a happy birthday.`
                    : `Be the first to wish ${name} a happy birthday.`}
            </p>
            {mine ? (
                <div className="k-birthday__actions">
                    <Hanko glyph="祝" size={42} label="Wished" fresh />
                    <span className="quiet">You wished {name} a happy birthday this year.</span>
                </div>
            ) : (
                <Button
                    variant="primary"
                    className="k-button--block"
                    disabled={busy}
                    onClick={() =>
                        router.post(
                            `/characters/${character.slug}/wishes`,
                            {},
                            { preserveScroll: true, onStart: () => setBusy(true), onFinish: () => setBusy(false) },
                        )
                    }
                >
                    <Icon name="cake" size={18} />
                    Wish {name} a happy birthday
                </Button>
            )}
        </section>
    );
}

/** A character in the "Born today" rail, in their series' colour, with a 祝 seal. */
export function BirthdayTile({ character }: { character: CharacterSpotlight }) {
    const colour = character.series?.theme_colour;

    return (
        <Link href={`/characters/${character.slug}`} className="tile k-themed" style={seriesTheme(colour)}>
            <span className="tile__art">
                <Portrait name={character.name} native={character.name_native} src={character.image_url} colour={colour} />
                <Hanko glyph="祝" size={32} className="tile__seal" />
            </span>
            <span className="tile__text">
                <span className="tile__title k-clamp-2">{character.name}</span>
                {character.series ? <span className="tile__meta">{character.series.title}</span> : null}
            </span>
        </Link>
    );
}

/** The fan's 推し at the top of Home, counting down to their birthday; on the day, a celebration. */
export function OshiPanel({ oshi }: { oshi: OshiCard }) {
    const { character, birthday } = oshi;
    const colour = character.series?.theme_colour;
    const name = firstName(character.name);

    return (
        <Link
            href={`/characters/${character.slug}`}
            className="k-birthday oshi-panel k-themed"
            style={seriesTheme(colour)}
            aria-label={`Your 推し, ${character.name}`}
        >
            {birthday?.today ? <Petals /> : null}
            <span className="oshi-panel__art">
                <Portrait
                    name={character.name}
                    native={character.name_native}
                    src={character.image_url}
                    colour={colour}
                    eager
                />
                <Hanko glyph="推" size={30} className="oshi-panel__seal" />
            </span>
            <span className="oshi-panel__text">
                <span className="k-eyebrow">Your 推し</span>
                <b className="oshi-panel__name">{character.name}</b>
                {character.series ? <span className="oshi-panel__series">{character.series.title}</span> : null}
                {birthday ? (
                    birthday.today ? (
                        <span className="oshi-panel__day k-series-ink" lang="ja">
                            お誕生日おめでとう!
                            <small lang="en">{oshi.wished ? ' You wished them well.' : ' Tap to wish them well.'}</small>
                        </span>
                    ) : (
                        <span className="oshi-panel__day">
                            <b className="k-num k-series-ink">{birthday.days_until}</b>{' '}
                            {birthday.days_until === 1 ? 'day' : 'days'} to {name}’s birthday
                        </span>
                    )
                ) : null}
            </span>
        </Link>
    );
}

/**
 * 聖地巡礼: the real places the story is set in. The phone works out how far away each one is
 * (Koma never hears where the fan is), and a place within a kilometre can be stamped.
 */
export function Pilgrimage({ places }: { places: PlaceLine[] }) {
    const { native } = usePage<SharedProps>().props;
    const [here, setHere] = useState<{ latitude: number; longitude: number } | null>(null);
    const [state, setState] = useState<'idle' | 'finding' | 'failed'>('idle');
    const [stamping, setStamping] = useState<number | null>(null);
    const [justStamped, setJustStamped] = useState<number | null>(null);

    useNativeEvent<Fix>(
        LOCATION_RECEIVED,
        (fix) => {
            if (fix.success && fix.latitude !== undefined && fix.longitude !== undefined) {
                setHere({ latitude: fix.latitude, longitude: fix.longitude });
                setState('idle');
            } else {
                setState('failed');
            }
        },
        native,
    );

    function locate() {
        setState('finding');
        if (native) {
            askPosition().catch(() => setState('failed'));
            return;
        }
        // In a browser (development), the browser's own location stays on the computer too.
        navigator.geolocation?.getCurrentPosition(
            (position) => {
                setHere({ latitude: position.coords.latitude, longitude: position.coords.longitude });
                setState('idle');
            },
            () => setState('failed'),
            { enableHighAccuracy: true, timeout: 15000 },
        );
    }

    const lines = useMemo(() => {
        const measured = places.map((place) => ({ place, metres: here ? distance(here, place) : null }));
        return here ? measured.sort((a, b) => (a.metres ?? 0) - (b.metres ?? 0)) : measured;
    }, [places, here]);

    return (
        <section className="section" aria-labelledby="places">
            <div className="k-section-head">
                <h2 id="places">
                    Places in the story <span className="kana">聖地巡礼</span>
                </h2>
            </div>
            <p className="quiet">
                Real places fans travel to. Stamp one when you’re there: your phone measures the distance, and Koma
                never learns where you are.
            </p>
            <ul className="places">
                {lines.map(({ place, metres }) => (
                    <li key={place.id} className="place">
                        {place.stamped ? (
                            <Hanko
                                glyph={place.name_native ?? place.name}
                                size={40}
                                square
                                fresh={justStamped === place.id}
                                label="Stamped"
                            />
                        ) : (
                            <span className="place__blank">
                                <Icon name="mapPin" size={18} />
                            </span>
                        )}
                        <span className="place__text">
                            <b>{place.name}</b>
                            <span>
                                {place.name_native ? <span lang="ja">{place.name_native} · </span> : null}
                                {place.stamps_count > 0
                                    ? `${formatCount(place.stamps_count)} ${place.stamps_count === 1 ? 'pilgrim' : 'pilgrims'}`
                                    : 'No pilgrims yet'}
                            </span>
                        </span>
                        <span className="place__end">
                        {metres !== null && metres <= STAMP_RANGE && !place.stamped ? (
                            <Button
                                variant="primary"
                                size="sm"
                                disabled={stamping !== null}
                                onClick={() =>
                                    router.post(
                                        `/places/${place.id}/stamps`,
                                        {},
                                        {
                                            preserveScroll: true,
                                            onStart: () => setStamping(place.id),
                                            onSuccess: () => setJustStamped(place.id),
                                            onFinish: () => setStamping(null),
                                        },
                                    )
                                }
                            >
                                Stamp
                            </Button>
                        ) : (
                            <span className="place__distance k-num">
                                {metres !== null ? formatDistance(metres) : null}
                            </span>
                        )}
                        {place.stamped ? (
                            <button
                                type="button"
                                className="place__undo"
                                aria-label={`Take the ${place.name} stamp out of your book`}
                                disabled={stamping !== null}
                                onClick={() =>
                                    router.delete(`/places/${place.id}/stamps`, {
                                        preserveScroll: true,
                                        onStart: () => setStamping(place.id),
                                        onFinish: () => setStamping(null),
                                    })
                                }
                            >
                                <Icon name="x" size={16} />
                            </button>
                        ) : null}
                        </span>
                    </li>
                ))}
            </ul>
            <div className="places__foot">
                <Button size="sm" onClick={locate} disabled={state === 'finding'}>
                    <Icon name="mapPin" size={16} />
                    {state === 'finding' ? 'Finding you…' : here ? 'Measure again' : 'How far am I?'}
                </Button>
                {state === 'failed' ? (
                    <span className="k-hint">Location is off for Koma. Turn it on in Settings to measure.</span>
                ) : null}
            </div>
        </section>
    );
}
