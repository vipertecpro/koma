import { Head, Link, router } from '@inertiajs/react';
import { Button, SeriesCover, formatCount, formatName } from '@koma/ui';
import type { FormEvent } from 'react';
import { useState } from 'react';

import AppShell from '../../components/AppShell';
import type { SeriesCard } from '../../types';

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
        <AppShell title="Series">
            <Head title="Series" />

            <form role="search" onSubmit={search} className="search">
                <label htmlFor="series-search" className="k-label">
                    Find a series
                </label>
                <div className="search__row">
                    <input
                        id="series-search"
                        type="search"
                        inputMode="search"
                        enterKeyHint="search"
                        className="k-input"
                        placeholder="Title"
                        value={query}
                        onChange={(event) => setQuery(event.target.value)}
                    />
                    <Button type="submit">Search</Button>
                </div>
            </form>

            {series.length === 0 ? (
                <p className="k-hand empty">{q ? `No series called “${q}”.` : 'The catalogue is empty.'}</p>
            ) : null}

            <ul className="series-grid">
                {series.map((item) => (
                    <li key={item.id}>
                        <Link href={`/series/${item.slug}`} className="series-card">
                            <SeriesCover id={item.id} title={item.title} native={item.title_native} size="md" />
                            <span className="series-card__title">{item.title}</span>
                            <span className="series-card__meta k-dot">
                                {[formatName(item.format), item.year].filter(Boolean).join(' · ')} ·{' '}
                                {formatCount(item.watchers_count)} watching
                            </span>
                        </Link>
                    </li>
                ))}
            </ul>

            {hasMore ? (
                <Button onClick={more} disabled={loading} className="older">
                    {loading ? 'Loading…' : 'More'}
                </Button>
            ) : null}
        </AppShell>
    );
}
