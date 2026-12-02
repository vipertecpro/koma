import { Head, Link, usePage } from '@inertiajs/react';
import {
    Backdrop,
    EpisodeStrip,
    Icon,
    Kanji,
    Poster,
    Reaction,
    SpoilerShield,
    buttonClass,
    formatName,
    seriesTheme,
} from '@koma/ui';
import type { ReactionKind } from '@koma/ui';
import { useState } from 'react';
import type { ReactNode } from 'react';

import CharacterTile from '@/components/CharacterTile';
import Rail from '@/components/Rail';
import SeriesTile from '@/components/SeriesTile';
import AppLayout from '@/layouts/AppLayout';
import type { CharacterCard, Featured, SeriesCard, SharedProps } from '@/types';

interface Props {
    fans: number;
    featured: Featured | null;
    cast: CharacterCard[];
    popular: SeriesCard[];
    top_rated: SeriesCard[];
}

const MILESTONES = [
    { code: 'M0', name: 'Foundations', state: 'done' },
    { code: 'M1', name: 'Accounts and profiles', state: 'done' },
    { code: 'M2', name: 'Series, characters, watchlist', state: 'done' },
    { code: 'M3', name: 'Posts and feed', state: 'next' },
    { code: 'M4', name: 'Messages', state: 'later' },
    { code: 'M5', name: 'Voice and video calls', state: 'later' },
    { code: 'M6', name: 'Reels, stories, media', state: 'later' },
    { code: 'M7', name: 'Live streaming', state: 'later' },
    { code: 'M8', name: 'Clubs and pages', state: 'later' },
    { code: 'M9', name: 'Events and market', state: 'later' },
    { code: 'M10', name: 'Discovery', state: 'later' },
    { code: 'M11', name: 'Launch', state: 'later' },
] as const;

/** The front door for guests: today's featured series, its cast, and what Koma is for. */
export default function Landing({ fans, featured, cast, popular, top_rated }: Props) {
    const { repository } = usePage<SharedProps>().props;
    const spotlight = featured?.series;

    return (
        <AppLayout>
            <Head title="Every series, every character, no spoilers" />

            <div className="k-themed" style={seriesTheme(spotlight?.theme_colour)}>
                <section className="relative isolate overflow-hidden">
                    <Backdrop src={spotlight?.cover_url}>
                        {spotlight?.title_native ? (
                            <Kanji className="absolute top-6 right-[max(16px,calc((100vw_-_var(--k-page))/2))] hidden lg:block">
                                {spotlight.title_native}
                            </Kanji>
                        ) : null}
                    </Backdrop>
                    <div className="k-page grid gap-12 pt-12 pb-16 md:pt-20 md:pb-24 lg:grid-cols-[minmax(0,1.1fr)_minmax(0,0.9fr)] lg:items-end">
                        <div className="grid content-end gap-6">
                            <p className="k-eyebrow m-0">An open-source home for anime fans</p>
                            <h1 className="m-0 text-[clamp(44px,7.4vw,92px)] leading-[0.95] font-semibold tracking-[-0.05em] text-balance">
                                Every series. Every character. <span className="k-series-ink">No spoilers.</span>
                            </h1>
                            <p className="m-0 max-w-[54ch] text-lg text-muted text-pretty">
                                Track what you watch, meet the casts behind the stories, and talk about the episode you
                                just saw. Anything about a later episode stays covered until your watchlist says you’ve
                                caught up.
                            </p>
                            <div className="flex flex-wrap gap-2">
                                <Link href="/join" className={buttonClass('primary', '', 'lg')}>
                                    Join Koma
                                </Link>
                                <Link href="/series" className={buttonClass('secondary', '', 'lg')}>
                                    Browse series
                                    <Icon name="arrowRight" size={17} />
                                </Link>
                            </div>
                            <p className="m-0 text-sm text-subtle">
                                <span className="font-medium text-muted tabular-nums">
                                    {new Intl.NumberFormat('en-US').format(fans)}
                                </span>{' '}
                                fans · Open source,{' '}
                                <a href={repository} className="k-link text-muted">
                                    read the code
                                </a>
                            </p>
                        </div>

                        {featured && spotlight ? (
                            <Link
                                href={`/series/${spotlight.slug}`}
                                className="group grid grid-cols-[112px_1fr] gap-5 rounded-[var(--k-r-xl)] border border-line bg-[color-mix(in_oklab,var(--k-surface)_72%,transparent)] p-4 no-underline backdrop-blur-xl transition-colors hover:border-line-strong sm:grid-cols-[140px_1fr]"
                            >
                                <Poster
                                    id={spotlight.id}
                                    title={spotlight.title}
                                    native={spotlight.title_native}
                                    src={spotlight.cover_url}
                                    colour={spotlight.theme_colour}
                                    eager
                                />
                                <span className="grid min-w-0 content-start gap-2 py-1">
                                    <span className="k-eyebrow k-series-ink">Featured today</span>
                                    <span className="text-xl leading-tight font-semibold tracking-[-0.02em] text-fg">
                                        {spotlight.title}
                                    </span>
                                    <span className="text-xs text-subtle">
                                        {[formatName(spotlight.format), spotlight.year, spotlight.studio]
                                            .filter(Boolean)
                                            .join(' · ')}
                                    </span>
                                    {featured.synopsis ? (
                                        <span className="k-clamp-3 text-sm text-muted">{featured.synopsis}</span>
                                    ) : null}
                                    <span className="mt-1 inline-flex items-center gap-1 text-sm font-medium text-fg">
                                        Open the series
                                        <Icon
                                            name="arrowRight"
                                            size={15}
                                            className="transition-transform group-hover:translate-x-0.5"
                                        />
                                    </span>
                                </span>
                            </Link>
                        ) : null}
                    </div>
                </section>

                {cast.length && spotlight ? (
                    <Rail
                        title={`The cast of ${spotlight.title}`}
                        href={`/series/${spotlight.slug}`}
                        action="Full cast"
                        item="clamp(150px, 42vw, 208px)"
                        className="mt-4"
                    >
                        {cast.map((character) => (
                            <CharacterTile key={character.slug} character={character} colour={spotlight.theme_colour} />
                        ))}
                    </Rail>
                ) : null}
            </div>

            {popular.length ? (
                <Rail title="Popular on Koma" href="/series" className="mt-16">
                    {popular.map((series, index) => (
                        <SeriesTile key={series.id} series={series} eager={index < 4} />
                    ))}
                </Rail>
            ) : null}

            {top_rated.length ? (
                <Rail title="Highest rated" href="/series" className="mt-14">
                    {top_rated.map((series) => (
                        <SeriesTile key={series.id} series={series} />
                    ))}
                </Rail>
            ) : null}

            <section className="k-page mt-24 grid gap-4 md:grid-cols-3">
                <Feature
                    title="A shield over spoilers"
                    text="Posts about an episode are covered until you’ve seen it. Tap to peek on purpose; nothing gives it away by accident."
                >
                    <SpoilerShield label="Episode 12">
                        <div className="grid min-h-32 content-center gap-1 p-4">
                            <span className="text-xs text-subtle">@haru_subs · Episode 12</span>
                            <b>I did not see that ending coming. The whole season was building to it.</b>
                        </div>
                    </SpoilerShield>
                </Feature>
                <Feature
                    title="Episode by episode"
                    text="Your watchlist knows where you are in every series, so the shield, your progress and your friends stay in step."
                >
                    <div className="grid gap-3 rounded-md border border-line bg-surface-2 p-4">
                        <div className="flex items-baseline justify-between text-sm">
                            <span className="font-medium">Watching</span>
                            <span className="k-num text-subtle">17 / 24</span>
                        </div>
                        <EpisodeStrip total={24} seen={17} covered={3} />
                    </div>
                </Feature>
                <Feature
                    title="Say it the way fans do"
                    text="Reactions in the words fans already use. Each one says what it means on hover and to screen readers."
                >
                    <Reactions />
                </Feature>
            </section>

            <section className="k-page mt-24">
                <div className="k-section-head">
                    <h2>Built in the open</h2>
                    <a href={repository} className="inline-flex items-center gap-1">
                        GitHub
                        <Icon name="external" size={14} />
                    </a>
                </div>
                <p className="mt-0 mb-6 max-w-[66ch] text-muted">
                    Laravel for Rust, React and PostgreSQL. Every milestone ships its feature with admin pages, mobile
                    screens, full-size seed data, benchmarks and a chapter of the guide.
                </p>
                <ol className="m-0 grid list-none gap-2 p-0 sm:grid-cols-2 lg:grid-cols-4">
                    {MILESTONES.map((milestone) => (
                        <li
                            key={milestone.code}
                            className="flex items-center gap-3 rounded-md border border-line bg-surface px-3.5 py-3 text-sm"
                            data-state={milestone.state}
                        >
                            <span
                                className={[
                                    'grid size-6 shrink-0 place-items-center rounded-full',
                                    milestone.state === 'done'
                                        ? 'bg-accent-soft text-accent'
                                        : 'bg-surface-3 text-subtle',
                                ].join(' ')}
                            >
                                {milestone.state === 'done' ? (
                                    <Icon name="check" size={13} strokeWidth={2.6} />
                                ) : (
                                    <span className="size-1.5 rounded-full bg-current" />
                                )}
                            </span>
                            <span className="k-num w-8 text-xs text-subtle">{milestone.code}</span>
                            <span className={milestone.state === 'later' ? 'text-muted' : 'font-medium'}>
                                {milestone.name}
                            </span>
                            {milestone.state === 'next' ? <span className="k-badge ml-auto">Next</span> : null}
                        </li>
                    ))}
                </ol>
            </section>
        </AppLayout>
    );
}

function Feature({ title, text, children }: { title: string; text: string; children: ReactNode }) {
    return (
        <article className="k-card grid content-start gap-4 p-5">
            {children}
            <div className="grid gap-1.5">
                <h3 className="m-0 text-base font-semibold">{title}</h3>
                <p className="m-0 text-sm text-muted">{text}</p>
            </div>
        </article>
    );
}

function Reactions() {
    const [counts, setCounts] = useState<Record<ReactionKind, number>>({
        doki: 1204,
        toutoi: 846,
        waku: 210,
        www: 38,
        gusun: 12,
        gogogo: 97,
    });
    const [mine, setMine] = useState<ReactionKind | null>('doki');

    function toggle(kind: ReactionKind, pressed: boolean) {
        setCounts((current) => {
            const next = { ...current };
            if (mine && mine !== kind) {
                next[mine] -= 1;
            }
            next[kind] += pressed ? 1 : -1;
            return next;
        });
        setMine(pressed ? kind : null);
    }

    return (
        <div className="flex min-h-32 flex-wrap content-center gap-2" role="group" aria-label="Reactions">
            {(Object.keys(counts) as ReactionKind[]).map((kind) => (
                <Reaction
                    key={kind}
                    kind={kind}
                    count={counts[kind]}
                    pressed={mine === kind}
                    onToggle={(pressed) => toggle(kind, pressed)}
                />
            ))}
        </div>
    );
}
