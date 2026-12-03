import { Head, Link } from '@inertiajs/react';
import { EmptyState, buttonClass, formatCount } from '@koma/ui';
import type { ReactNode } from 'react';

import CharacterTile from '@/components/CharacterTile';
import SeriesTile from '@/components/SeriesTile';
import AppLayout from '@/layouts/AppLayout';
import { TagChip } from '@/pages/Search';
import type { Explore as ExploreData } from '@/types';

/**
 * What fans are talking about this week: the tags they use most, the series the most different
 * fans post about, and the characters most often chosen as 推し. The same for everyone, so the
 * server keeps it for five minutes.
 */
export default function Explore({ explore }: { explore: ExploreData }) {
    const quiet = !explore.trending.length && !explore.active.length && !explore.loved.length;

    return (
        <AppLayout>
            <Head title="Explore" />
            <header className="k-page grid gap-4 pt-8 md:pt-12">
                <div className="grid gap-1.5">
                    <p className="k-eyebrow m-0">
                        <span className="font-jp">探索</span> · Explore
                    </p>
                    <h1 className="m-0 text-[clamp(28px,4vw,40px)] leading-tight font-semibold tracking-[-0.03em]">
                        What fans are talking about
                    </h1>
                </div>
                <form action="/search" method="get" role="search" className="flex max-w-[560px] gap-2">
                    <label htmlFor="explore-q" className="sr-only">
                        Search series, characters, fans and tags
                    </label>
                    <input
                        id="explore-q"
                        name="q"
                        type="search"
                        maxLength={100}
                        placeholder="Series, characters, fans, #tags"
                        className="k-input k-input--search"
                        enterKeyHint="search"
                    />
                    <button type="submit" className={buttonClass('primary')}>
                        Search
                    </button>
                </form>
            </header>

            <div className="k-page grid gap-12 pt-8 pb-16">
                {quiet ? (
                    <EmptyState
                        title="A quiet week so far"
                        action={
                            <Link href="/series" className={buttonClass('secondary', '', 'sm')}>
                                Browse every series
                            </Link>
                        }
                    >
                        When fans post this week, the tags and series they talk about show up here.
                    </EmptyState>
                ) : null}

                <Section title="Trending tags" note="This week" show={explore.trending.length > 0}>
                    <ol className="m-0 flex list-none flex-wrap gap-2 p-0">
                        {explore.trending.map((tag) => (
                            <li key={tag.name}>
                                <TagChip tag={tag} />
                            </li>
                        ))}
                    </ol>
                </Section>

                <Section title="Talked about this week" note="Most fans posting" show={explore.active.length > 0}>
                    <ol className="m-0 grid list-none grid-cols-[repeat(auto-fill,minmax(140px,1fr))] gap-x-4 gap-y-6 p-0">
                        {explore.active.map(({ series, fans, posts }) => (
                            <li key={series.slug} className="grid content-start gap-1.5">
                                <SeriesTile series={series} />
                                <span className="text-xs text-muted">
                                    <span className="k-num">{formatCount(fans)}</span> {fans === 1 ? 'fan' : 'fans'} ·{' '}
                                    <span className="k-num">{formatCount(posts)}</span> {posts === 1 ? 'post' : 'posts'}
                                </span>
                            </li>
                        ))}
                    </ol>
                </Section>

                <Section title="Most loved" note="Chosen as 推し" show={explore.loved.length > 0}>
                    <ol className="m-0 grid list-none grid-cols-[repeat(auto-fill,minmax(120px,1fr))] gap-x-4 gap-y-6 p-0">
                        {explore.loved.map(({ character, fans }) => (
                            <li key={character.slug} className="grid content-start gap-1.5">
                                <CharacterTile character={character} />
                                <span className="text-xs text-muted">
                                    <span className="k-num">{formatCount(fans)}</span> {fans === 1 ? 'fan' : 'fans'}
                                </span>
                            </li>
                        ))}
                    </ol>
                </Section>
            </div>
        </AppLayout>
    );
}

function Section({ title, note, show, children }: { title: string; note: string; show: boolean; children: ReactNode }) {
    if (!show) return null;
    return (
        <section className="grid gap-4" aria-label={title}>
            <div className="flex items-baseline justify-between gap-3">
                <h2 className="m-0 text-lg font-semibold tracking-tight">{title}</h2>
                <span className="text-xs text-muted">{note}</span>
            </div>
            {children}
        </section>
    );
}
