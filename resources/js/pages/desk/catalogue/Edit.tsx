import { Form, Head, Link } from '@inertiajs/react';
import { Button, SeriesCover, TextArea, TextField } from '@koma/ui';

import DeskLayout from '@/layouts/DeskLayout';
import type { EpisodeLine, SeriesCard } from '@/types';

interface Props {
    series: SeriesCard | null;
    synopsis: string | null;
    window: number;
    genres: string[];
    episodes?: EpisodeLine[];
}

/** Adds a series, or edits one and appends its episodes. */
export default function Edit({ series, synopsis, window, genres, episodes = [] }: Props) {
    const action = series ? `/desk/catalogue/${series.slug}` : '/desk/catalogue';

    return (
        <DeskLayout title={series ? series.title : 'Add a series'}>
            <Head title={`${series ? series.title : 'Add a series'} · The Desk`} />
            <Link href="/desk/catalogue" className="mb-4 inline-block text-sm">
                ← Catalogue
            </Link>
            <div className="grid gap-8 lg:grid-cols-[1fr_220px]">
                <Form action={action} method={series ? 'put' : 'post'} className="grid max-w-2xl gap-4">
                    {({ errors, processing }) => (
                        <>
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
                                error={errors.title_native}
                            />
                            <TextArea
                                label="Synopsis"
                                name="synopsis"
                                defaultValue={synopsis ?? ''}
                                rows={4}
                                error={errors.synopsis}
                            />
                            <div className="grid gap-4 sm:grid-cols-3">
                                <div>
                                    <label className="k-label" htmlFor="format">
                                        Format
                                    </label>
                                    <select
                                        id="format"
                                        name="format"
                                        defaultValue={series?.format ?? 'tv'}
                                        className="k-select"
                                    >
                                        <option value="tv">TV</option>
                                        <option value="movie">Movie</option>
                                        <option value="ova">OVA</option>
                                        <option value="ona">ONA</option>
                                    </select>
                                </div>
                                <div>
                                    <label className="k-label" htmlFor="status">
                                        Status
                                    </label>
                                    <select
                                        id="status"
                                        name="status"
                                        defaultValue={series?.status ?? 'upcoming'}
                                        className="k-select"
                                    >
                                        <option value="airing">Airing</option>
                                        <option value="finished">Finished</option>
                                        <option value="upcoming">Upcoming</option>
                                    </select>
                                </div>
                                <div>
                                    <label className="k-label" htmlFor="season">
                                        Season
                                    </label>
                                    <select
                                        id="season"
                                        name="season"
                                        defaultValue={series?.season ?? ''}
                                        className="k-select"
                                    >
                                        <option value="">None</option>
                                        <option value="winter">Winter</option>
                                        <option value="spring">Spring</option>
                                        <option value="summer">Summer</option>
                                        <option value="fall">Fall</option>
                                    </select>
                                </div>
                            </div>
                            <div className="grid gap-4 sm:grid-cols-3">
                                <TextField
                                    label="Year"
                                    name="year"
                                    type="number"
                                    defaultValue={series?.year ?? ''}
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
                                    error={errors.spoiler_window_days}
                                    required
                                />
                            </div>
                            <fieldset>
                                <legend className="k-label">Genres</legend>
                                <div className="flex flex-wrap gap-2">
                                    {genres.map((genre) => (
                                        <label key={genre} className="k-check">
                                            <input
                                                type="checkbox"
                                                name="genres[]"
                                                value={genre}
                                                defaultChecked={series?.genres.includes(genre)}
                                            />{' '}
                                            {genre}
                                        </label>
                                    ))}
                                </div>
                            </fieldset>
                            <Button type="submit" variant="spot" disabled={processing} className="justify-self-start">
                                {series ? 'Save' : 'Add series'}
                            </Button>
                        </>
                    )}
                </Form>
                {series ? (
                    <div className="hidden lg:block">
                        <SeriesCover id={series.id} title={series.title} native={series.title_native} />
                        <Link href={`/series/${series.slug}`} className="mt-2 inline-block text-sm">
                            View public page →
                        </Link>
                    </div>
                ) : null}
            </div>

            {series ? (
                <section className="mt-10 max-w-3xl">
                    <h2 className="mb-3 font-display text-2xl">Episodes</h2>
                    <div className="k-panel overflow-x-auto">
                        <table className="k-table">
                            <thead>
                                <tr>
                                    <th>#</th>
                                    <th>Title</th>
                                    <th>Aired</th>
                                    <th className="text-right">Minutes</th>
                                </tr>
                            </thead>
                            <tbody>
                                {episodes.map((episode) => (
                                    <tr key={episode.number}>
                                        <td className="font-dot">{episode.number}</td>
                                        <td>{episode.title}</td>
                                        <td>{episode.aired ?? '—'}</td>
                                        <td className="text-right">{episode.duration_minutes}</td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                    <Form
                        action={`/desk/catalogue/${series.slug}/episodes`}
                        method="post"
                        resetOnSuccess
                        className="mt-4 grid gap-3 sm:grid-cols-[minmax(0,1fr)_250px_100px_auto] sm:items-end"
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
                                    error={errors.duration_minutes}
                                    required
                                />
                                <Button type="submit" disabled={processing}>
                                    Add episode
                                </Button>
                            </>
                        )}
                    </Form>
                </section>
            ) : null}
        </DeskLayout>
    );
}
