import { Head, Link } from '@inertiajs/react';
import { Avatar, EmptyState, Portrait, buttonClass, formatCount } from '@koma/ui';
import type { ReactNode } from 'react';

import { PreviewLink } from '@/components/PreviewLink';
import SeriesTile from '@/components/SeriesTile';
import VerifiedBadge from '@/components/VerifiedBadge';
import AppLayout from '@/layouts/AppLayout';
import type { CharacterHit, FanHit, SearchKind, SearchResults, TagHit } from '@/types';

const KINDS: { kind: SearchKind; label: string }[] = [
    { kind: 'all', label: 'All' },
    { kind: 'series', label: 'Series' },
    { kind: 'characters', label: 'Characters' },
    { kind: 'fans', label: 'Fans' },
    { kind: 'tags', label: 'Tags' },
];

export function searchHref(q: string, kind: SearchKind = 'all', page = 1): string {
    const params = new URLSearchParams({ q });
    if (kind !== 'all') params.set('kind', kind);
    if (page > 1) params.set('page', String(page));
    return `/search?${params.toString()}`;
}

/**
 * Search across series (any title, in any script, typos forgiven), characters, fans and tags.
 * "All" shows a few of each; a kind shows twenty at a time.
 */
export default function Search({ results }: { results: SearchResults }) {
    const { q, kind, page } = results;
    const searched = q.trim().length >= 2;
    const nothing =
        searched &&
        !results.series.items.length &&
        !results.characters.items.length &&
        !results.fans.items.length &&
        !results.tags.items.length;
    const more = kind !== 'all' && (results[kind] as { more: boolean }).more;

    return (
        <AppLayout>
            <Head title={searched ? `${q} · Search` : 'Search'} />
            <header className="k-page grid gap-4 pt-8 md:pt-12">
                <div className="grid gap-1.5">
                    <p className="k-eyebrow m-0">
                        <span className="font-jp">検索</span> · Search
                    </p>
                    <h1 className="m-0 text-[clamp(28px,4vw,40px)] leading-tight font-semibold tracking-[-0.03em] break-words">
                        {searched ? `“${q}”` : 'Search Koma'}
                    </h1>
                </div>
                <form action="/search" method="get" role="search" className="flex max-w-[560px] gap-2">
                    <label htmlFor="search-page-q" className="sr-only">
                        Search series, characters, fans and tags
                    </label>
                    <input
                        id="search-page-q"
                        name="q"
                        type="search"
                        defaultValue={q}
                        maxLength={100}
                        placeholder="Series, characters, fans, #tags"
                        className="k-input k-input--search"
                        enterKeyHint="search"
                    />
                    {kind !== 'all' ? <input type="hidden" name="kind" value={kind} /> : null}
                    <button type="submit" className={buttonClass('primary')}>
                        Search
                    </button>
                </form>
                {searched ? (
                    <nav aria-label="What to search" className="k-tabs">
                        {KINDS.map((item) => (
                            <Link
                                key={item.kind}
                                href={searchHref(q, item.kind)}
                                className="k-tab"
                                aria-current={item.kind === kind ? 'page' : undefined}
                            >
                                {item.label}
                            </Link>
                        ))}
                    </nav>
                ) : null}
            </header>

            <div className="k-page grid gap-10 pt-6 pb-16">
                {!searched ? (
                    <EmptyState
                        title="What are you looking for?"
                        action={
                            <Link href="/explore" className={buttonClass('secondary', '', 'sm')}>
                                See what's trending
                            </Link>
                        }
                    >
                        Type two or more letters: a title in English, romaji or Japanese, a character, a fan's name or
                        @handle, or a #tag.
                    </EmptyState>
                ) : nothing ? (
                    <EmptyState
                        title="Nothing matches yet"
                        action={
                            <Link href="/series" className={buttonClass('secondary', '', 'sm')}>
                                Browse every series
                            </Link>
                        }
                    >
                        Try fewer words, another spelling, or the Japanese title.
                    </EmptyState>
                ) : (
                    <>
                        <Section
                            title="Series"
                            show={results.series.items.length > 0}
                            more={kind === 'all' && results.series.more ? searchHref(q, 'series') : null}
                        >
                            <div className="grid grid-cols-[repeat(auto-fill,minmax(140px,1fr))] gap-x-4 gap-y-6">
                                {results.series.items.map((series) => (
                                    <SeriesTile key={series.slug} series={series} />
                                ))}
                            </div>
                        </Section>
                        <Section
                            title="Characters"
                            show={results.characters.items.length > 0}
                            more={kind === 'all' && results.characters.more ? searchHref(q, 'characters') : null}
                        >
                            <ul className="k-hits">
                                {results.characters.items.map((character) => (
                                    <CharacterRow key={character.slug} character={character} />
                                ))}
                            </ul>
                        </Section>
                        <Section
                            title="Fans"
                            show={results.fans.items.length > 0}
                            more={kind === 'all' && results.fans.more ? searchHref(q, 'fans') : null}
                        >
                            <ul className="k-hits">
                                {results.fans.items.map((fan) => (
                                    <FanRow key={fan.handle} fan={fan} />
                                ))}
                            </ul>
                        </Section>
                        <Section
                            title="Tags"
                            show={results.tags.items.length > 0}
                            more={kind === 'all' && results.tags.more ? searchHref(q, 'tags') : null}
                        >
                            <ul className="m-0 flex list-none flex-wrap gap-2 p-0">
                                {results.tags.items.map((tag) => (
                                    <li key={tag.name}>
                                        <TagChip tag={tag} />
                                    </li>
                                ))}
                            </ul>
                        </Section>
                        {kind !== 'all' && (page > 1 || more) ? (
                            <nav aria-label="Pages" className="flex items-center justify-between gap-3">
                                {page > 1 ? (
                                    <Link
                                        href={searchHref(q, kind, page - 1)}
                                        className={buttonClass('secondary', '', 'sm')}
                                    >
                                        ← Previous
                                    </Link>
                                ) : (
                                    <span />
                                )}
                                {more ? (
                                    <Link
                                        href={searchHref(q, kind, page + 1)}
                                        className={buttonClass('secondary', '', 'sm')}
                                    >
                                        Next →
                                    </Link>
                                ) : null}
                            </nav>
                        ) : null}
                    </>
                )}
            </div>
        </AppLayout>
    );
}

function Section({
    title,
    show,
    more,
    children,
}: {
    title: string;
    show: boolean;
    more: string | null;
    children: ReactNode;
}) {
    if (!show) return null;
    return (
        <section className="grid gap-4" aria-label={title}>
            <div className="flex items-baseline justify-between gap-3">
                <h2 className="m-0 text-lg font-semibold tracking-tight">{title}</h2>
                {more ? (
                    <Link href={more} className="k-link text-sm">
                        See all {title.toLowerCase()}
                    </Link>
                ) : null}
            </div>
            {children}
        </section>
    );
}

function CharacterRow({ character }: { character: CharacterHit }) {
    return (
        <li>
            <PreviewLink kind="character" slug={character.slug} className="k-hit">
                <Portrait
                    name={character.name}
                    native={character.name_native}
                    src={character.image_url}
                    className="k-hit__picture"
                />
                <span className="k-hit__text">
                    <span className="k-hit__title">{character.name}</span>
                    <span className="k-hit__meta">
                        {[character.name_native, character.series].filter(Boolean).join(' · ')}
                    </span>
                </span>
            </PreviewLink>
        </li>
    );
}

function FanRow({ fan }: { fan: FanHit }) {
    return (
        <li>
            <Link href={`/@${fan.handle}`} className="k-hit">
                <Avatar src={fan.avatar_url} name={fan.name} size={44} />
                <span className="k-hit__text">
                    <span className="k-hit__title">
                        {fan.name}
                        {fan.verified ? <VerifiedBadge size={14} /> : null}
                    </span>
                    <span className="k-hit__meta">
                        @{fan.handle} · <span className="k-num">{formatCount(fan.followers_count)}</span>{' '}
                        {fan.followers_count === 1 ? 'follower' : 'followers'}
                    </span>
                </span>
            </Link>
        </li>
    );
}

export function TagChip({ tag }: { tag: TagHit | { name: string; posts: number } }) {
    const count = 'posts_count' in tag ? tag.posts_count : tag.posts;
    return (
        <Link href={`/tags/${encodeURIComponent(tag.name)}`} className="k-chip">
            #{tag.name}
            <span className="k-num text-muted">{formatCount(count)}</span>
        </Link>
    );
}
