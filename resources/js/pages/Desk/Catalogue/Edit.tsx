import { Form, Head, Link, router } from '@inertiajs/react';
import { Button, Card, Icon, Poster, SelectField, TextArea, TextField, buttonClass, formatCount } from '@koma/ui';

import DeskLayout from '@/layouts/DeskLayout';
import type { EpisodeLine, PlaceLine, SeriesCard } from '@/types';

interface Props {
    series: SeriesCard | null;
    synopsis: string | null;
    window: number;
    /** `YYYY-MM-DD`, or null when unknown. */
    premiered_on: string | null;
    genres: string[];
    episodes?: EpisodeLine[];
    places?: PlaceLine[];
}

/** Adds a series, or edits one and appends its episodes. */
export default function Edit({ series, synopsis, window, premiered_on, genres, episodes = [], places = [] }: Props) {
    const action = series ? `/desk/catalogue/${series.slug}` : '/desk/catalogue';

    return (
        <DeskLayout
            title={series ? series.title : 'Add a series'}
            back={{ href: '/desk/catalogue', label: 'Catalogue' }}
            actions={
                series ? (
                    <Link href={`/series/${series.slug}`} className={buttonClass('secondary', '', 'sm')}>
                        View public page
                        <Icon name="arrowRight" size={14} />
                    </Link>
                ) : null
            }
        >
            <Head title={`${series ? series.title : 'Add a series'} · The Desk`} />
            <div className={series ? 'grid gap-6 lg:grid-cols-[minmax(0,1fr)_200px] lg:gap-8' : 'max-w-3xl'}>
                <div className="grid min-w-0 content-start gap-6">
                    <Card padded={false} className="overflow-hidden">
                        <Form action={action} method={series ? 'put' : 'post'}>
                            {({ errors, processing }) => (
                                <>
                                    <div className="grid gap-4 p-4 sm:p-6">
                                        <h2 className="k-eyebrow m-0">Titles</h2>
                                        <div className="grid gap-4 sm:grid-cols-2">
                                            <TextField
                                                label="Title"
                                                name="title"
                                                defaultValue={series?.title}
                                                error={errors.title}
                                                required
                                            />
                                            <TextField
                                                label="Native title"
                                                name="title_native"
                                                defaultValue={series?.title_native ?? ''}
                                                className="font-jp"
                                                error={errors.title_native}
                                            />
                                        </div>
                                        <TextArea
                                            label="Synopsis"
                                            name="synopsis"
                                            defaultValue={synopsis ?? ''}
                                            rows={4}
                                            error={errors.synopsis}
                                        />
                                    </div>

                                    <div className="grid gap-4 border-t border-line p-4 sm:p-6">
                                        <h2 className="k-eyebrow m-0">Release</h2>
                                        <div className="grid gap-4 sm:grid-cols-3">
                                            <SelectField
                                                label="Format"
                                                id="format"
                                                name="format"
                                                defaultValue={series?.format ?? 'tv'}
                                            >
                                                <option value="tv">TV</option>
                                                <option value="movie">Movie</option>
                                                <option value="ova">OVA</option>
                                                <option value="ona">ONA</option>
                                            </SelectField>
                                            <SelectField
                                                label="Status"
                                                id="status"
                                                name="status"
                                                defaultValue={series?.status ?? 'upcoming'}
                                            >
                                                <option value="airing">Airing</option>
                                                <option value="finished">Finished</option>
                                                <option value="upcoming">Upcoming</option>
                                            </SelectField>
                                            <SelectField
                                                label="Season"
                                                id="season"
                                                name="season"
                                                defaultValue={series?.season ?? ''}
                                            >
                                                <option value="">None</option>
                                                <option value="winter">Winter</option>
                                                <option value="spring">Spring</option>
                                                <option value="summer">Summer</option>
                                                <option value="fall">Fall</option>
                                            </SelectField>
                                        </div>
                                        <div className="grid gap-4 sm:grid-cols-3">
                                            <TextField
                                                label="Year"
                                                name="year"
                                                type="number"
                                                defaultValue={series?.year ?? ''}
                                                className="k-num"
                                                error={errors.year}
                                            />
                                            <TextField
                                                label="Studio"
                                                name="studio"
                                                defaultValue={series?.studio ?? ''}
                                                error={errors.studio}
                                            />
                                            <TextField
                                                label="Spoiler window (days)"
                                                name="spoiler_window_days"
                                                type="number"
                                                defaultValue={window}
                                                className="k-num"
                                                error={errors.spoiler_window_days}
                                                required
                                            />
                                        </div>
                                        <div className="grid gap-4 sm:grid-cols-3">
                                            <SelectField
                                                label="Origin"
                                                id="country"
                                                name="country"
                                                defaultValue={series?.country ?? 'JP'}
                                                error={errors.country}
                                                hint="Donghua and aeni have their own lists in Browse."
                                            >
                                                <option value="JP">Japan (anime)</option>
                                                <option value="CN">China (donghua)</option>
                                                <option value="KR">Korea (aeni)</option>
                                            </SelectField>
                                            <TextField
                                                label="Premiered on"
                                                name="premiered_on"
                                                type="date"
                                                defaultValue={premiered_on ?? ''}
                                                className="k-num"
                                                error={errors.premiered_on}
                                                hint="Left empty, the first day of its season. That guess follows a corrected year or season."
                                            />
                                        </div>
                                    </div>

                                    <fieldset className="m-0 min-w-0 border-0 border-t border-solid border-line p-4 sm:p-6">
                                        <legend className="sr-only">Genres</legend>
                                        <p aria-hidden="true" className="k-eyebrow m-0 mb-3">
                                            Genres
                                        </p>
                                        <div className="flex flex-wrap gap-1.5">
                                            {genres.map((genre) => (
                                                <label
                                                    key={genre}
                                                    className="k-chip h-8 cursor-pointer gap-2 pl-2.5 text-[13px] transition-colors hover:border-line-strong hover:text-fg has-[:checked]:border-line-strong has-[:checked]:bg-surface-3 has-[:checked]:text-fg"
                                                >
                                                    <input
                                                        type="checkbox"
                                                        name="genres[]"
                                                        value={genre}
                                                        defaultChecked={series?.genres.includes(genre)}
                                                        className="k-check size-3.5"
                                                    />
                                                    {genre}
                                                </label>
                                            ))}
                                        </div>
                                    </fieldset>

                                    <div className="flex items-center justify-end gap-3 border-t border-line bg-bg-raised px-4 py-3 sm:px-6">
                                        <Button type="submit" variant="primary" disabled={processing}>
                                            {series ? 'Save' : 'Add series'}
                                        </Button>
                                    </div>
                                </>
                            )}
                        </Form>
                    </Card>

                    {series ? (
                        <Card
                            title="Episodes"
                            padded={false}
                            className="overflow-hidden"
                            actions={<span className="k-num text-xs text-subtle">{episodes.length}</span>}
                        >
                            <div className="overflow-x-auto">
                                <table className="k-table [&_td]:py-2">
                                    <thead>
                                        <tr>
                                            <th className="w-14">#</th>
                                            <th>Title</th>
                                            <th>Aired</th>
                                            <th className="text-right">Minutes</th>
                                        </tr>
                                    </thead>
                                    <tbody>
                                        {episodes.map((episode) => (
                                            <tr key={episode.number}>
                                                <td className="font-mono text-muted tabular-nums">{episode.number}</td>
                                                <td className="text-fg">{episode.title}</td>
                                                <td className="whitespace-nowrap text-muted">{episode.aired ?? '—'}</td>
                                                <td className="k-num">{episode.duration_minutes}</td>
                                            </tr>
                                        ))}
                                    </tbody>
                                </table>
                            </div>
                            {episodes.length === 0 ? (
                                <p className="m-0 border-t border-line px-6 py-8 text-center text-sm text-muted">
                                    No episodes yet. Add the first one below.
                                </p>
                            ) : null}
                            <Form
                                action={`/desk/catalogue/${series.slug}/episodes`}
                                method="post"
                                resetOnSuccess
                                className="grid gap-3 border-t border-line bg-bg-raised p-4 sm:grid-cols-[minmax(0,1fr)_220px_96px_auto] sm:items-end sm:px-[18px]"
                            >
                                {({ errors, processing }) => (
                                    <>
                                        <TextField
                                            label={`Episode ${episodes.length + 1} title`}
                                            name="title"
                                            error={errors.title}
                                            required
                                        />
                                        <TextField
                                            label="Aired (UTC)"
                                            name="aired_at"
                                            type="datetime-local"
                                            error={errors.aired_at}
                                        />
                                        <TextField
                                            label="Minutes"
                                            name="duration_minutes"
                                            type="number"
                                            defaultValue={24}
                                            className="k-num"
                                            error={errors.duration_minutes}
                                            required
                                        />
                                        <Button type="submit" disabled={processing} className="h-10">
                                            <Icon name="plus" size={16} />
                                            Add episode
                                        </Button>
                                    </>
                                )}
                            </Form>
                        </Card>
                    ) : null}

                    {series ? <Places series={series} places={places} /> : null}
                </div>

                {series ? (
                    <aside className="hidden lg:block">
                        <div className="sticky top-8 grid gap-3">
                            <Poster
                                id={series.id}
                                title={series.title}
                                native={series.title_native}
                                src={series.cover_url}
                                colour={series.theme_colour}
                                className="rounded-md shadow-[var(--k-shadow-2)]"
                            />
                            <p className="m-0 text-xs text-subtle">
                                <span className="k-num">{series.episodes_count}</span> episodes ·{' '}
                                <span className="k-num">{formatCount(series.watchers_count)}</span> watching
                            </p>
                        </div>
                    </aside>
                ) : null}
            </div>
        </DeskLayout>
    );
}

/**
 * The real places the series is set in, from Wikidata. A wrong one can be taken off the series;
 * the place itself, and any stamps fans gave it, stay.
 */
function Places({ series, places }: { series: SeriesCard; places: PlaceLine[] }) {
    return (
        <Card
            title="Places in the story"
            padded={false}
            className="overflow-hidden"
            actions={<span className="k-num text-xs text-subtle">{places.length}</span>}
        >
            {places.length > 0 ? (
                <div className="overflow-x-auto">
                    <table className="k-table [&_td]:py-2">
                        <thead>
                            <tr>
                                <th>Place</th>
                                <th className="max-sm:hidden">Where</th>
                                <th className="text-right">Stamps</th>
                                <th className="w-24">
                                    <span className="sr-only">Actions</span>
                                </th>
                            </tr>
                        </thead>
                        <tbody>
                            {places.map((place) => (
                                <tr key={place.id}>
                                    <td>
                                        <span className="block text-fg">{place.name}</span>
                                        {place.name_native ? (
                                            <span lang="ja" className="font-jp text-xs text-subtle">
                                                {place.name_native}
                                            </span>
                                        ) : null}
                                    </td>
                                    <td className="whitespace-nowrap max-sm:hidden">
                                        <a
                                            href={`https://www.openstreetmap.org/?mlat=${place.latitude}&mlon=${place.longitude}#map=16/${place.latitude}/${place.longitude}`}
                                            target="_blank"
                                            rel="noreferrer noopener"
                                            className="font-mono text-xs text-muted tabular-nums hover:text-fg"
                                        >
                                            {place.latitude.toFixed(4)}, {place.longitude.toFixed(4)}
                                        </a>
                                    </td>
                                    <td className="k-num">{formatCount(place.stamps_count)}</td>
                                    <td className="text-right">
                                        <Button
                                            size="sm"
                                            variant="ghost"
                                            onClick={() =>
                                                router.delete(`/desk/catalogue/${series.slug}/places/${place.id}`, {
                                                    preserveScroll: true,
                                                })
                                            }
                                        >
                                            Remove
                                        </Button>
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
            ) : (
                <p className="m-0 px-6 py-8 text-center text-sm text-muted">
                    Wikidata lists no real places for this series yet.
                </p>
            )}
            <p className="m-0 border-t border-line bg-bg-raised px-4 py-3 text-xs text-subtle sm:px-[18px]">
                Places come from Wikidata’s narrative location (P840). Removing one takes it off this series only, and
                is recorded in the audit log.
            </p>
        </Card>
    );
}
