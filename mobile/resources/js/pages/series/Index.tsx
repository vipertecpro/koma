import { Head, Link, router } from '@inertiajs/react';
import { Button, EmptyState, Icon, buttonClass } from '@koma/ui';
import type { FormEvent } from 'react';
import { useState } from 'react';

import AppShell from '../../components/AppShell';
import SeriesTile from '../../components/SeriesTile';
import type { SeriesCard } from '../../types';

/** The catalogue, most watched first, as a two-column shelf of posters, searchable by title. */
export default function Index({
    q,
    series,
    page,
    hasMore,
}: {
    q: string;
    series: SeriesCard[];
    page: number;
    hasMore: boolean;
}) {
    const [query, setQuery] = useState(q);
    const [loading, setLoading] = useState(false);

    function search(event: FormEvent) {
        event.preventDefault();
        router.get('/series', query.trim() ? { q: query.trim() } : {}, { preserveState: true, replace: true });
    }

    // The server merges each page into `series`. The URL keeps only the search, so a refresh
    // starts again from the most watched.
    function more() {
        router.reload({
            data: { page: page + 1 },
            only: ['series', 'page', 'hasMore'],
            preserveUrl: true,
            onStart: () => setLoading(true),
            onFinish: () => setLoading(false),
        });
    }

    return (
        <AppShell>
            <Head title={q ? `“${q}” · Series` : 'Series'} />

            <header className="page-head">
                <p className="k-eyebrow">Catalogue</p>
                <h1 className="page-title">Browse series</h1>
            </header>

            <div className="search-block">
                <form role="search" onSubmit={search} className="search">
                    <label htmlFor="series-search" className="sr-only">
                        Search by title
                    </label>
                    <input
                        id="series-search"
                        type="search"
                        inputMode="search"
                        enterKeyHint="search"
                        autoComplete="off"
                        className="k-input k-input--search"
                        placeholder="Search by title"
                        value={query}
                        onChange={(event) => setQuery(event.target.value)}
                    />
                    <Button type="submit">Search</Button>
                </form>

                {q ? (
                    <p className="search__summary">
                        <span>
                            Results for <b>“{q}”</b>
                        </span>
                        <Link href="/series" className="search__clear" onClick={() => setQuery('')}>
                            <Icon name="x" size={14} />
                            Clear
                        </Link>
                    </p>
                ) : null}
            </div>

            {series.length ? (
                <ul className="poster-grid">
                    {series.map((item, index) => (
                        <li key={item.id}>
                            <SeriesTile series={item} eager={index < 4} />
                        </li>
                    ))}
                </ul>
            ) : q ? (
                <EmptyState
                    title="Nothing matches"
                    action={
                        <Link href="/series" className={buttonClass()} onClick={() => setQuery('')}>
                            Show everything
                        </Link>
                    }
                >
                    No series called “{q}”. Try a shorter title.
                </EmptyState>
            ) : (
                <EmptyState title="The catalogue is empty">Series appear here once the server imports them.</EmptyState>
            )}

            {hasMore ? (
                <Button onClick={more} disabled={loading} className="k-button--block">
                    {loading ? 'Loading…' : 'More series'}
                </Button>
            ) : null}
        </AppShell>
    );
}
