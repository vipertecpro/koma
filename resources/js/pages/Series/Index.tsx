import { Head, Link } from '@inertiajs/react';
import { EmptyState, Icon, buttonClass } from '@koma/ui';

import SeriesTile from '@/components/SeriesTile';
import AppLayout from '@/layouts/AppLayout';
import type { SeriesCard } from '@/types';

interface Props {
    series: SeriesCard[];
    genres: string[];
    filters: { q: string; genre: string; status: string };
    page: number;
    has_more: boolean;
}

const STATUSES = [
    { value: '', label: 'All' },
    { value: 'airing', label: 'Airing' },
    { value: 'finished', label: 'Finished' },
    { value: 'upcoming', label: 'Upcoming' },
];

/** The catalogue, most-watched first, narrowed by title, genre and status. */
export default function Index({ series, genres, filters, page, has_more }: Props) {
    const href = (changes: Partial<Props['filters'] & { page: number }>) => {
        const next = { ...filters, page: 1, ...changes };
        const params = new URLSearchParams();
        for (const [key, value] of Object.entries(next)) {
            if (value && !(key === 'page' && value === 1)) {
                params.set(key, String(value));
            }
        }
        const query = params.toString();

        return query ? `/series?${query}` : '/series';
    };
    const filtered = Boolean(filters.q || filters.genre || filters.status);

    return (
        <AppLayout>
            <Head title={filters.genre ? `${filters.genre} series` : 'Browse series'} />
            <div className="k-page grid gap-6 pt-8 md:pt-12">
                <header className="grid gap-5 md:grid-cols-[1fr_minmax(0,380px)] md:items-end">
                    <div className="grid gap-2">
                        <p className="k-eyebrow m-0">Catalogue</p>
                        <h1 className="m-0 text-[clamp(30px,4.4vw,44px)] leading-tight font-semibold tracking-[-0.03em]">
                            {filters.genre || 'Browse series'}
                        </h1>
                    </div>
                    <form action="/series" method="get" role="search" className="flex gap-2">
                        {filters.genre ? <input type="hidden" name="genre" value={filters.genre} /> : null}
                        {filters.status ? <input type="hidden" name="status" value={filters.status} /> : null}
                        <label htmlFor="series-q" className="sr-only">
                            Search by title
                        </label>
                        <input
                            id="series-q"
                            name="q"
                            type="search"
                            defaultValue={filters.q}
                            placeholder="Search by title"
                            className="k-input k-input--search"
                        />
                        <button type="submit" className={buttonClass('primary')}>
                            Search
                        </button>
                    </form>
                </header>

                <div className="grid gap-3">
                    <nav aria-label="Genres" className="k-rail [--k-rail-item:auto] gap-2 pb-1">
                        <Link
                            href={href({ genre: '' })}
                            className="k-chip no-underline"
                            aria-current={filters.genre ? undefined : 'page'}
                        >
                            All genres
                        </Link>
                        {genres.map((genre) => (
                            <Link
                                key={genre}
                                href={href({ genre })}
                                className="k-chip no-underline"
                                aria-current={filters.genre === genre ? 'page' : undefined}
                            >
                                {genre}
                            </Link>
                        ))}
                    </nav>
                    <div className="flex flex-wrap items-center justify-between gap-3">
                        <nav aria-label="Status" className="k-segmented">
                            {STATUSES.map((status) => (
                                <Link
                                    key={status.value}
                                    href={href({ status: status.value })}
                                    aria-current={filters.status === status.value ? 'page' : undefined}
                                    className="no-underline"
                                >
                                    {status.label}
                                </Link>
                            ))}
                        </nav>
                        {filtered ? (
                            <Link
                                href="/series"
                                className="inline-flex items-center gap-1 text-sm text-muted no-underline hover:text-fg"
                            >
                                <Icon name="x" size={15} />
                                Clear filters
                            </Link>
                        ) : null}
                    </div>
                </div>

                {filters.q ? (
                    <p className="m-0 text-sm text-muted">
                        Results for <b className="text-fg">“{filters.q}”</b>
                    </p>
                ) : null}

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
                        Try a shorter title, or another genre.
                    </EmptyState>
                )}

                {page > 1 || has_more ? (
                    <nav className="mt-4 flex items-center justify-between gap-3" aria-label="Pages">
                        {page > 1 ? (
                            <Link href={href({ page: page - 1 })} className={buttonClass('secondary')}>
                                <Icon name="chevronLeft" size={16} />
                                Previous
                            </Link>
                        ) : (
                            <span />
                        )}
                        <span className="k-num text-sm text-subtle">Page {page}</span>
                        {has_more ? (
                            <Link href={href({ page: page + 1 })} className={buttonClass('secondary')}>
                                Next
                                <Icon name="chevronRight" size={16} />
                            </Link>
                        ) : (
                            <span />
                        )}
                    </nav>
                ) : null}
            </div>
        </AppLayout>
    );
}
