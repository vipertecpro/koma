import { Form, Head, Link } from '@inertiajs/react';
import { Button, Card, Icon, Poster, buttonClass, formatCount, formatName } from '@koma/ui';

import DeskLayout, { DeskEmpty, DeskTableFooter } from '@/layouts/DeskLayout';
import type { SeriesCard } from '@/types';

const statusLabel = { airing: 'Airing', finished: 'Finished', upcoming: 'Upcoming' } as const;

const ORIGINS = { JP: 'Japan', CN: 'China', KR: 'Korea' } as const;

export default function Index({ series, q }: { series: SeriesCard[]; q: string }) {
    return (
        <DeskLayout
            title="Catalogue"
            description="Every series on Koma. Edit details, or add episodes as they air."
            actions={
                <Link href="/desk/catalogue/new" className={buttonClass('primary')}>
                    <Icon name="plus" size={16} />
                    Add a series
                </Link>
            }
        >
            <Head title="Catalogue · The Desk" />
            <Form action="/desk/catalogue" method="get" className="mb-4 flex flex-wrap items-center gap-2">
                <div className="w-full sm:w-auto sm:min-w-72 sm:flex-1 lg:max-w-sm">
                    <label className="sr-only" htmlFor="q">
                        Title contains
                    </label>
                    <input
                        id="q"
                        name="q"
                        defaultValue={q}
                        placeholder="Title contains…"
                        className="k-input k-input--search h-9 text-sm"
                        type="search"
                    />
                </div>
                <Button type="submit">Search</Button>
            </Form>

            <Card padded={false} className="overflow-hidden">
                <div className="overflow-x-auto">
                    <table className="k-table min-w-[760px] [&_td]:py-2">
                        <thead>
                            <tr>
                                <th>Series</th>
                                <th>Format</th>
                                <th>Origin</th>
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
                                        <Link
                                            href={`/desk/catalogue/${item.slug}`}
                                            className="group flex items-center gap-3 rounded-xs no-underline"
                                        >
                                            <Poster
                                                id={item.id}
                                                title={item.title}
                                                native={item.title_native}
                                                src={item.cover_url}
                                                colour={item.theme_colour}
                                                className="w-6 shrink-0 rounded-xs"
                                            />
                                            <span className="min-w-0">
                                                <span className="block truncate font-medium text-fg group-hover:text-accent">
                                                    {item.title}
                                                </span>
                                                {item.title_native ? (
                                                    <span className="block truncate font-jp text-xs text-subtle">
                                                        {item.title_native}
                                                    </span>
                                                ) : null}
                                            </span>
                                        </Link>
                                    </td>
                                    <td>
                                        <span className="k-badge">{formatName(item.format)}</span>
                                    </td>
                                    <td className="whitespace-nowrap text-muted">{ORIGINS[item.country]}</td>
                                    <td>
                                        <span className={item.status === 'airing' ? 'k-chip k-chip--airing' : 'k-chip'}>
                                            {statusLabel[item.status]}
                                        </span>
                                    </td>
                                    <td className="whitespace-nowrap text-muted capitalize">
                                        {[item.season, item.year].filter(Boolean).join(' ') || '—'}
                                    </td>
                                    <td className="k-num">{item.episodes_count}</td>
                                    <td className="k-num">{formatCount(item.watchers_count)}</td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
                {series.length === 0 ? (
                    <DeskEmpty title="No series match">Try another word from the title.</DeskEmpty>
                ) : (
                    <DeskTableFooter>Newest 50 shown. Search to find older ones.</DeskTableFooter>
                )}
            </Card>
        </DeskLayout>
    );
}
