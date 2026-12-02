import { Form, Head, Link } from '@inertiajs/react';
import { Button, buttonClass, formatCount } from '@koma/ui';

import DeskLayout from '@/layouts/DeskLayout';
import type { SeriesCard } from '@/types';

export default function Index({ series, q }: { series: SeriesCard[]; q: string }) {
    return (
        <DeskLayout
            title="Catalogue"
            actions={
                <Link href="/desk/catalogue/new" className={buttonClass('spot')}>
                    Add a series
                </Link>
            }
        >
            <Head title="Catalogue · The Desk" />
            <Form action="/desk/catalogue" method="get" className="mb-5 flex flex-wrap items-end gap-3">
                <div className="min-w-64 flex-1">
                    <label className="k-label" htmlFor="q">
                        Title contains
                    </label>
                    <input id="q" name="q" defaultValue={q} className="k-input" type="search" />
                </div>
                <Button type="submit">Search</Button>
            </Form>
            <div className="k-panel overflow-x-auto">
                <table className="k-table">
                    <thead>
                        <tr>
                            <th>Series</th>
                            <th>Format</th>
                            <th>Status</th>
                            <th>Season</th>
                            <th className="text-right">Episodes</th>
                            <th className="text-right">Watchers</th>
                        </tr>
                    </thead>
                    <tbody>
                        {series.map((item) => (
                            <tr key={item.id}>
                                <td>
                                    <Link href={`/desk/catalogue/${item.slug}`} className="font-medium">
                                        {item.title}
                                    </Link>
                                    {item.title_native ? (
                                        <span className="ml-2 text-sm text-pencil">{item.title_native}</span>
                                    ) : null}
                                </td>
                                <td className="font-dot text-xs uppercase">{item.format}</td>
                                <td>{item.status}</td>
                                <td>
                                    {item.season} {item.year}
                                </td>
                                <td className="text-right font-dot">{item.episodes_count}</td>
                                <td className="text-right font-dot">{formatCount(item.watchers_count)}</td>
                            </tr>
                        ))}
                    </tbody>
                </table>
            </div>
            {series.length === 0 ? <p className="mt-4 text-pencil">No series match.</p> : null}
            <p className="mt-4 text-sm text-pencil">Newest 50 shown. Search to find older ones.</p>
        </DeskLayout>
    );
}
