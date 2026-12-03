import { Head, Link, router, usePage } from '@inertiajs/react';
import { BrowseFilterForm, EmptyState, Icon, Sheet, browseHref, buttonClass, revealCurrent } from '@koma/ui';
import type { BrowseParams } from '@koma/ui';
import { useState } from 'react';
import type { FormEvent } from 'react';

import SeriesTile from '@/components/SeriesTile';
import AppLayout from '@/layouts/AppLayout';
import type { BrowseFilters, BrowseMenu, SeriesCard, SharedProps } from '@/types';

interface Props {
    series: SeriesCard[];
    filters: BrowseFilters;
    page: number;
    has_more: boolean;
    /** How many series start with each letter, only in A to Z. */
    letters: { letter: string; count: number }[] | null;
}

const LETTERS = [...'abcdefghijklmnopqrstuvwxyz'.split(''), '0'];

/**
 * The catalogue as lists (Popular, Newest, Ongoing, Recently added, A to Z) narrowed by type,
 * origin and genre. Every control is a link to `/series` with query parameters, so a list can be
 * bookmarked and shared, and the header's menu is only a shortcut to the same addresses.
 */
export default function Index({ series, filters, page, has_more, letters }: Props) {
    const { browse } = usePage<SharedProps>().props;
    const [sheet, setSheet] = useState(false);

    const current: BrowseParams = { ...filters };
    const narrowing: BrowseParams = {
        format: filters.format,
        origin: filters.origin,
        genre: filters.genre,
        q: filters.q,
    };
    const active = [filters.format, filters.origin, filters.genre].filter(Boolean).length;
    const heading = title(filters, browse);
    // A status no list stands for (`?status=finished`) gets a chip of its own, so it can be seen
    // and removed.
    const list = currentList(filters, browse);
    const status = filters.status && !list ? filters.status : null;

    const search = (event: FormEvent<HTMLFormElement>) => {
        event.preventDefault();
        const q = new FormData(event.currentTarget).get('q');
        router.get(browseHref({ ...current, letter: null, q: typeof q === 'string' ? q.trim() : '', page: null }));
    };
    const keep: BrowseParams = { sort: filters.sort, status: filters.status, q: filters.q, letter: filters.letter };
    const apply = (chosen: { format: string; origin: string; genre: string }) => {
        setSheet(false);
        router.get(browseHref({ ...keep, ...chosen }));
    };

    return (
        <AppLayout>
            <Head title={heading} />
            <div className="k-page grid grid-cols-[minmax(0,1fr)] gap-6 pt-8 md:pt-12">
                <header className="grid gap-5 md:grid-cols-[1fr_minmax(0,380px)] md:items-end">
                    <div className="grid gap-2">
                        <p className="k-eyebrow m-0">Catalogue</p>
                        <h1 className="m-0 text-[clamp(30px,4.4vw,44px)] leading-tight font-semibold tracking-[-0.03em]">
                            {heading}
                        </h1>
                    </div>
                    <form action="/series" method="get" role="search" className="flex gap-2" onSubmit={search}>
                        <label htmlFor="series-q" className="sr-only">
                            Search by title
                        </label>
                        <input
                            id="series-q"
                            name="q"
                            type="search"
                            defaultValue={filters.q ?? ''}
                            placeholder="Search by title"
                            className="k-input k-input--search"
                        />
                        <button type="submit" className={buttonClass('primary')}>
                            Search
                        </button>
                    </form>
                </header>

                <div className="grid min-w-0 gap-3">
                    <div className="flex min-w-0 items-center gap-2">
                        <nav
                            ref={revealCurrent}
                            aria-label="Lists"
                            className="k-rail min-w-0 flex-1 justify-start [--k-rail-item:auto] gap-2 pb-1"
                        >
                            {(browse?.lists ?? []).map((item) => (
                                <Link
                                    key={item.label}
                                    href={browseHref({ ...narrowing, ...item.query })}
                                    className="k-chip h-8 px-3 no-underline"
                                    aria-current={item === list ? 'page' : undefined}
                                >
                                    {item.label}
                                </Link>
                            ))}
                        </nav>
                        <button
                            type="button"
                            className={buttonClass('secondary', 'shrink-0', 'sm')}
                            onClick={() => setSheet(true)}
                            aria-haspopup="dialog"
                        >
                            <Icon name="filter" size={15} />
                            Filters
                            {active ? <span className="k-badge">{active}</span> : null}
                        </button>
                    </div>

                    {active || filters.q || status ? (
                        <div className="flex flex-wrap items-center gap-2">
                            {applied(filters, browse, status).map((filter) => (
                                <Link
                                    key={filter.key}
                                    href={browseHref({ ...current, [filter.key]: null, page: null })}
                                    className="k-chip h-8 gap-1.5 px-3 no-underline"
                                    aria-label={`Remove filter: ${filter.label}`}
                                >
                                    {filter.label}
                                    <Icon name="x" size={13} />
                                </Link>
                            ))}
                            <Link
                                href={browseHref({ sort: filters.sort, status: status ? null : filters.status })}
                                className="ml-1 text-sm text-muted no-underline hover:text-fg"
                            >
                                Clear filters
                            </Link>
                        </div>
                    ) : null}

                    {letters ? <LetterRow filters={filters} letters={letters} /> : null}
                </div>

                {series.length ? (
                    <ul className="m-0 grid list-none grid-cols-2 gap-x-4 gap-y-7 p-0 sm:grid-cols-3 md:grid-cols-4 lg:grid-cols-6">
                        {series.map((item, index) => (
                            <li key={item.id}>
                                <SeriesTile series={item} eager={index < 6} />
                            </li>
                        ))}
                    </ul>
                ) : (
                    <EmptyState
                        title="Nothing matches"
                        action={
                            <Link href="/series" className={buttonClass('secondary')}>
                                Clear filters
                            </Link>
                        }
                    >
                        Try a shorter title, or fewer filters.
                    </EmptyState>
                )}

                {page > 1 || has_more ? (
                    <nav className="mt-4 flex items-center justify-between gap-3" aria-label="Pages">
                        {page > 1 ? (
                            <Link
                                href={browseHref({ ...current, page: page - 1 })}
                                className={buttonClass('secondary')}
                            >
                                <Icon name="chevronLeft" size={16} />
                                Previous
                            </Link>
                        ) : (
                            <span />
                        )}
                        <span className="k-num text-sm text-subtle">Page {page}</span>
                        {has_more ? (
                            <Link
                                href={browseHref({ ...current, page: page + 1 })}
                                className={buttonClass('secondary')}
                            >
                                Next
                                <Icon name="chevronRight" size={16} />
                            </Link>
                        ) : (
                            <span />
                        )}
                    </nav>
                ) : null}
            </div>

            {browse ? (
                <Sheet open={sheet} onClose={() => setSheet(false)} title="Filters">
                    {/* Remounted on each opening, so choices left unsent don't linger. */}
                    <BrowseFilterForm key={String(sheet)} value={filters} menu={browse} onApply={apply} />
                </Sheet>
            ) : null}
        </AppLayout>
    );
}

/** A to Z's first letters; a letter with no series under the other filters can't be picked. */
function LetterRow({ filters, letters }: { filters: BrowseFilters; letters: { letter: string; count: number }[] }) {
    const counts = new Map(letters.map((row) => [row.letter, row.count]));
    const base: BrowseParams = { ...filters, sort: 'title', page: null };

    return (
        <nav
            ref={revealCurrent}
            aria-label="First letter"
            className="k-rail justify-start [--k-rail-item:auto] gap-1.5 pb-1"
        >
            {[null, ...LETTERS].map((letter) => {
                const label = letter === null ? 'All' : letter === '0' ? '#' : letter.toUpperCase();
                const here = filters.letter === letter;
                if (letter !== null && !counts.get(letter) && !here) {
                    // A link with no address: still read out as a letter, but marked unavailable.
                    return (
                        <a
                            key={letter}
                            role="link"
                            aria-disabled="true"
                            className="k-chip h-8 min-w-8 justify-center no-underline"
                        >
                            {label}
                        </a>
                    );
                }
                return (
                    <Link
                        key={letter ?? 'all'}
                        href={browseHref({ ...base, letter })}
                        className="k-chip h-8 min-w-8 justify-center no-underline"
                        aria-current={here ? 'page' : undefined}
                        aria-label={letter === '0' ? 'Titles starting with a number or symbol' : undefined}
                    >
                        {label}
                    </Link>
                );
            })}
        </nav>
    );
}

/** The list (Popular, Newest, ...) the filters' order and status are, if any. */
function currentList(filters: BrowseFilters, browse: BrowseMenu | undefined): BrowseMenu['lists'][number] | undefined {
    return browse?.lists.find(
        (item) => (item.query.sort ?? 'popular') === filters.sort && (item.query.status ?? null) === filters.status,
    );
}

/** The page's heading: the narrowest thing the reader chose. */
function title(filters: BrowseFilters, browse: BrowseMenu | undefined): string {
    if (filters.genre) return filters.genre;
    const origin = browse?.origins.find((option) => option.value === filters.origin);
    if (origin) return origin.label;
    const format = browse?.formats.find((option) => option.value === filters.format);
    if (format) return format.label;
    const list = currentList(filters, browse);
    if (list && list.label !== 'Popular') return list.label;

    return 'Browse series';
}

/** The filters in use, each with a link that removes it. */
function applied(
    filters: BrowseFilters,
    browse: BrowseMenu | undefined,
    status: string | null,
): { key: string; label: string }[] {
    const label = (options: { value: string; label: string }[] | undefined, value: string) =>
        options?.find((option) => option.value === value)?.label ?? value;

    return [
        status ? { key: 'status', label: label(browse?.statuses, status) } : null,
        filters.format ? { key: 'format', label: label(browse?.formats, filters.format) } : null,
        filters.origin ? { key: 'origin', label: label(browse?.origins, filters.origin) } : null,
        filters.genre ? { key: 'genre', label: filters.genre } : null,
        filters.q ? { key: 'q', label: `“${filters.q}”` } : null,
    ].filter((filter): filter is { key: string; label: string } => filter !== null);
}
