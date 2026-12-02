import { Form, Head, Link, usePage } from '@inertiajs/react';
import { Button, SeriesCover, buttonClass, formatCount } from '@koma/ui';

import AppLayout from '@/layouts/AppLayout';
import SiteLayout from '@/layouts/SiteLayout';
import type { SeriesCard, SharedProps } from '@/types';

interface Props {
    series: SeriesCard[];
    genres: string[];
    filters: { q: string; genre: string; status: string };
    page: number;
    has_more: boolean;
}

export default function Index({ series, genres, filters, page, has_more }: Props) {
    const { auth } = usePage<SharedProps>().props;
    const Layout = auth.user ? AppLayout : SiteLayout;
    const query = (nextPage: number) => {
        const params = new URLSearchParams({
            q: filters.q,
            genre: filters.genre,
            status: filters.status,
            page: String(nextPage),
        });
        return `/series?${params}`;
    };

    return (
        <Layout>
            <Head title="Series" />
            <div className={auth.user ? '' : 'mx-auto max-w-6xl px-[max(16px,env(safe-area-inset-left))] py-8'}>
                <h1 className="mb-5 font-display text-4xl">Series</h1>
                <Form action="/series" method="get" className="mb-6 flex flex-wrap items-end gap-2">
                    <div className="min-w-56 flex-1">
                        <label className="k-label" htmlFor="series-q">
                            Title
                        </label>
                        <input id="series-q" name="q" type="search" defaultValue={filters.q} className="k-input" />
                    </div>
                    <select name="genre" defaultValue={filters.genre} className="k-select w-auto" aria-label="Genre">
                        <option value="">Any genre</option>
                        {genres.map((genre) => (
                            <option key={genre}>{genre}</option>
                        ))}
                    </select>
                    <select name="status" defaultValue={filters.status} className="k-select w-auto" aria-label="Status">
                        <option value="">Any status</option>
                        <option value="airing">Airing</option>
                        <option value="finished">Finished</option>
                        <option value="upcoming">Upcoming</option>
                    </select>
                    <Button type="submit">Search</Button>
                </Form>

                {series.length === 0 ? (
                    <p className="font-hand text-xl text-pencil">No series match. Try another title.</p>
                ) : null}
                <ul className="grid grid-cols-2 gap-4 sm:grid-cols-3 lg:grid-cols-4">
                    {series.map((item) => (
                        <li key={item.id}>
                            <Link href={`/series/${item.slug}`} className="group block no-underline">
                                <div className="transition-transform group-hover:-rotate-1">
                                    <SeriesCover id={item.id} title={item.title} native={item.title_native} />
                                </div>
                                <p className="mt-2 font-dot text-xs text-pencil uppercase">
                                    {item.format} · {item.season} {item.year} · {formatCount(item.watchers_count)}{' '}
                                    watching
                                </p>
                            </Link>
                        </li>
                    ))}
                </ul>
                <div className="mt-8 flex gap-3">
                    {page > 1 ? (
                        <Link href={query(page - 1)} className={buttonClass()}>
                            Previous
                        </Link>
                    ) : null}
                    {has_more ? (
                        <Link href={query(page + 1)} className={buttonClass()}>
                            Next
                        </Link>
                    ) : null}
                </div>
            </div>
        </Layout>
    );
}
