import { Head, Link, router } from '@inertiajs/react';
import { Avatar, Backdrop, Button, Icon, Kanji, Poster, buttonClass, formatName, seriesTheme } from '@koma/ui';
import { useState } from 'react';

import AppShell from '../components/AppShell';
import { BirthdayTile, OshiPanel } from '../components/Bonds';
import Rail from '../components/Rail';
import SeriesTile from '../components/SeriesTile';
import type { Discover, Featured, Me } from '../types';

type OfflineReason = 'ca_missing' | 'unreachable' | 'http_error' | 'bad_payload';

type ApiStatus =
    | { online: true; url: string; app: string; api: string; version: string; laravelRust: string }
    | { online: false; url: string; reason: OfflineReason; status: number | null };

/**
 * The first screen. Signed-in fans get a greeting, today's featured series in its own colour,
 * where they left off, and what everyone is watching. Guests get a welcome and the way in. When
 * the server can't be reached, that is all the screen says, with a way to try again.
 */
export default function Home({ api, me, discover }: { api: ApiStatus; me: Me | null; discover: Discover | null }) {
    const [checking, setChecking] = useState(false);
    const fan = me !== null || discover !== null;

    // Connected: only refresh the status line. Offline: the rest of the screen is missing too,
    // so fetch it all (the server skips the fan's data while it is still offline).
    function checkAgain() {
        router.reload({
            only: api.online ? ['api'] : undefined,
            onStart: () => setChecking(true),
            onFinish: () => setChecking(false),
        });
    }

    return (
        <AppShell
            action={
                me ? (
                    <Link href="/me" className="shell__avatar" aria-label="Me">
                        <Avatar src={me.avatar_url} name={me.name} size={32} />
                    </Link>
                ) : null
            }
        >
            <Head title="Home" />

            {!api.online ? (
                <Unreachable api={api} checking={checking} onCheck={checkAgain} />
            ) : fan ? (
                <>
                    <header className="page-head">
                        <p className="k-eyebrow">
                            <span className="kana">おかえり</span>
                            {me ? ' · Welcome back' : null}
                        </p>
                        <h1 className="page-title">{me ? me.name.split(' ')[0] : 'Welcome back'}</h1>
                    </header>
                    {discover ? <Shelves discover={discover} /> : <ShelvesMissing />}
                </>
            ) : (
                <Welcome />
            )}

            {api.online ? <Connected api={api} checking={checking} onCheck={checkAgain} /> : null}
        </AppShell>
    );
}

function Shelves({ discover }: { discover: Discover }) {
    const { featured, continuing, airing, popular, top_rated, oshi, born_today } = discover;

    return (
        <>
            {oshi ? <OshiPanel oshi={oshi} /> : null}

            {featured ? <Spotlight featured={featured} /> : null}

            {continuing.length ? (
                <Rail title="Continue watching">
                    {continuing.map(({ series, progress }, index) => (
                        <SeriesTile key={series.id} series={series} progress={progress} eager={index < 3} />
                    ))}
                </Rail>
            ) : (
                <section className="nudge k-card">
                    <span className="nudge__icon">
                        <Icon name="bookmark" size={20} />
                    </span>
                    <div className="nudge__text">
                        <b>Your watchlist is empty</b>
                        <span>Add what you're watching and Koma keeps your place, episode by episode.</span>
                    </div>
                    <Link href="/series" className={buttonClass('primary', 'k-button--block')}>
                        Find a series
                    </Link>
                </section>
            )}

            {born_today.length ? (
                <Rail
                    title={
                        <>
                            Born today <span className="kana">お誕生日</span>
                        </>
                    }
                    item="136px"
                >
                    {born_today.map((character) => (
                        <BirthdayTile key={character.slug} character={character} />
                    ))}
                </Rail>
            ) : null}

            {airing.length ? (
                <Rail title="Airing now">
                    {airing.map((series) => (
                        <SeriesTile key={series.id} series={series} />
                    ))}
                </Rail>
            ) : null}

            {popular.length ? (
                <Rail title="Popular on Koma" href="/series">
                    {popular.map((series) => (
                        <SeriesTile key={series.id} series={series} />
                    ))}
                </Rail>
            ) : null}

            {top_rated.length ? (
                <Rail title="Highest rated">
                    {top_rated.map((series) => (
                        <SeriesTile key={series.id} series={series} />
                    ))}
                </Rail>
            ) : null}
        </>
    );
}

/** Today's featured series as a card in its own colour: the key art washed behind it. */
function Spotlight({ featured }: { featured: Featured }) {
    const { series } = featured;
    const href = `/series/${series.slug}`;

    return (
        <section
            className="spotlight k-themed"
            style={seriesTheme(series.theme_colour)}
            aria-labelledby="spotlight-title"
        >
            <Backdrop src={series.cover_url} />
            <div className="spotlight__top">
                <Link href={href} className="spotlight__poster" tabIndex={-1} aria-hidden="true">
                    <Poster
                        id={series.id}
                        title={series.title}
                        native={series.title_native}
                        src={series.cover_url}
                        colour={series.theme_colour}
                        eager
                    />
                </Link>
                <div className="spotlight__text">
                    <p className="k-eyebrow k-series-ink">Featured today</p>
                    <h2 id="spotlight-title" className="spotlight__title">
                        <Link href={href}>{series.title}</Link>
                    </h2>
                    {series.title_native ? (
                        <p className="spotlight__native k-series-ink">{series.title_native}</p>
                    ) : null}
                    <p className="spotlight__meta">
                        {[
                            formatName(series.format),
                            series.year,
                            series.episodes_count ? `${series.episodes_count} episodes` : null,
                        ]
                            .filter(Boolean)
                            .join(' · ')}
                        {series.score ? (
                            <span className="k-score">
                                <Icon name="star" size={11} strokeWidth={2.2} />
                                {series.score.toFixed(1)}
                            </span>
                        ) : null}
                    </p>
                </div>
            </div>
            {featured.synopsis ? <p className="spotlight__synopsis k-clamp-3">{featured.synopsis}</p> : null}
            <Link href={href} className={buttonClass('primary', 'k-button--block')}>
                Open the series
                <Icon name="arrowRight" size={16} />
            </Link>
        </section>
    );
}

/** The fan is signed in, but their shelves didn't load. Say so, and offer to try just those again. */
function ShelvesMissing() {
    const [loading, setLoading] = useState(false);

    return (
        <section className="nudge k-card" aria-live="polite">
            <span className="nudge__icon">
                <Icon name="compass" size={20} />
            </span>
            <div className="nudge__text">
                <b>Your shelves didn't load</b>
                <span>The server answered, but not with today's series. It may be busy.</span>
            </div>
            <Button
                className="k-button--block"
                disabled={loading}
                onClick={() =>
                    router.reload({
                        only: ['discover'],
                        onStart: () => setLoading(true),
                        onFinish: () => setLoading(false),
                    })
                }
            >
                {loading ? 'Loading…' : 'Try again'}
            </Button>
        </section>
    );
}

function Welcome() {
    return (
        <section className="welcome" aria-labelledby="welcome-title">
            <Backdrop>
                <Kanji className="welcome__kanji">コマ</Kanji>
            </Backdrop>
            <p className="k-eyebrow">For anime fans</p>
            <h1 id="welcome-title" className="welcome__title">
                Every series you love, one panel at a time.
            </h1>
            <p className="lede">
                Koma keeps your place in every series, episode by episode, and keeps spoilers away until you've
                caught up.
            </p>
            <Link href="/login" className={buttonClass('primary', 'k-button--block', 'lg')}>
                Sign in
            </Link>
            <p className="welcome__note">New to Koma? Join on the web first, then sign in here.</p>
        </section>
    );
}

/** A quiet line at the foot of the screen: which server this is, and that it answers. */
function Connected({
    api,
    checking,
    onCheck,
}: {
    api: Extract<ApiStatus, { online: true }>;
    checking: boolean;
    onCheck: () => void;
}) {
    return (
        <section className="status" aria-label="API status" aria-live="polite">
            <span className="status__dot" aria-hidden="true" />
            <div className="status__text">
                <b>Connected</b>
                <span className="status__detail">
                    {host(api.url)} · API {api.api} {api.version} · Laravel for Rust {api.laravelRust}
                </span>
            </div>
            <Button variant="ghost" size="sm" onClick={onCheck} disabled={checking}>
                {checking ? 'Checking…' : 'Check again'}
            </Button>
        </section>
    );
}

/** No server, no screen: what went wrong, where we tried, and a way to try again. */
function Unreachable({
    api,
    checking,
    onCheck,
}: {
    api: Extract<ApiStatus, { online: false }>;
    checking: boolean;
    onCheck: () => void;
}) {
    const reasons: Record<OfflineReason, string> = {
        unreachable: 'No answer from the server. It may be down, or this device may not be able to reach it.',
        http_error: `The server answered with HTTP ${api.status}.`,
        bad_payload: "The server answered, but not with Koma's API details.",
        ca_missing: 'The CA bundle set in KOMA_API_CA is not on this device.',
    };

    return (
        <section className="notice k-card" aria-labelledby="offline-title" aria-live="polite">
            <span className="notice__icon">
                <Icon name="wifiOff" size={22} />
            </span>
            <h1 id="offline-title" className="notice__title">
                Can't reach Koma
            </h1>
            <p className="notice__text">{reasons[api.reason]}</p>
            <dl className="notice__facts">
                <dt>Server</dt>
                <dd className="k-num">{api.url}</dd>
            </dl>
            <Button variant="primary" className="k-button--block" onClick={onCheck} disabled={checking}>
                {checking ? 'Checking…' : 'Check again'}
            </Button>
        </section>
    );
}

function host(url: string): string {
    try {
        return new URL(url).host;
    } catch {
        return url;
    }
}
