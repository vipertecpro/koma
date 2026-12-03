import { Head, Link, router, usePage } from '@inertiajs/react';
import { Avatar, Button, Icon, seriesTheme } from '@koma/ui';
import { useEffect, useId, useRef, useState } from 'react';
import type { FormEvent } from 'react';

import AppLayout from '@/layouts/AppLayout';
import type { SeriesCard, SharedProps } from '@/types';

interface SeriesOption {
    slug: string;
    title: string;
    year: number | null;
    episodes_count: number;
    theme_colour: string | null;
    cover_url: string | null;
}

interface Props {
    series: SeriesCard | null;
    episode: number | null;
    /** Track C (community): the club this post goes to, when the fan came from one. */
    club?: { slug: string; name: string } | null;
    /** Track C (community): the page this post is written as, when a manager came from one. */
    page?: { slug: string; name: string } | null;
    limits: { body: number; pictures: number };
}

interface Picked {
    file: File;
    preview: string;
    alt: string;
}

const MAX_BYTES = 10 * 1024 * 1024;

/** The composer: words, up to four pictures, what it's about, and whether it spoils it. */
export default function Create({
    series: initialSeries,
    episode: initialEpisode,
    club = null,
    page = null,
    limits,
}: Props) {
    const { auth } = usePage<SharedProps>().props;
    const me = auth.user!;
    const [body, setBody] = useState('');
    const [pictures, setPictures] = useState<Picked[]>([]);
    const [series, setSeries] = useState<SeriesOption | null>(initialSeries);
    const [episode, setEpisode] = useState<string>(initialEpisode ? String(initialEpisode) : '');
    const [spoiler, setSpoiler] = useState(initialEpisode !== null);
    const [spoilerTouched, setSpoilerTouched] = useState(false);
    const [errors, setErrors] = useState<Record<string, string>>({});
    const [busy, setBusy] = useState(false);
    const fileInput = useRef<HTMLInputElement>(null);

    const left = limits.body - body.length;
    const counterState = left < 0 ? 'over' : left <= 100 ? 'near' : 'ok';
    const empty = body.trim() === '' && pictures.length === 0;

    // Revoke preview URLs when pictures leave the tray, so they don't hold memory.
    useEffect(() => () => pictures.forEach((picture) => URL.revokeObjectURL(picture.preview)), [pictures]);

    const addFiles = (files: FileList | null) => {
        if (!files) return;
        const room = limits.pictures - pictures.length;
        const chosen = Array.from(files).slice(0, room);
        const tooBig = chosen.find((file) => file.size > MAX_BYTES);
        if (tooBig) {
            setErrors({ photos: `${tooBig.name} is over 10 MB.` });
            return;
        }
        setErrors(({ photos: _photos, ...rest }) => rest);
        setPictures((current) => [
            ...current,
            ...chosen.map((file) => ({ file, preview: URL.createObjectURL(file), alt: '' })),
        ]);
    };

    const chooseEpisode = (value: string) => {
        setEpisode(value);
        if (!spoilerTouched) setSpoiler(value !== '');
    };

    const submit = (event: FormEvent) => {
        event.preventDefault();
        const data = new FormData();
        data.append('body', body);
        pictures.forEach((picture) => {
            data.append('photos[]', picture.file);
            data.append('alts[]', picture.alt);
        });
        if (series) data.append('series', series.slug);
        if (series && episode) data.append('episode', episode);
        if (spoiler) data.append('spoiler', '1');
        if (club) data.append('club', club.slug);
        if (page) data.append('page', page.slug);

        router.post('/posts', data, {
            onStart: () => setBusy(true),
            onFinish: () => setBusy(false),
            onError: (bag) => setErrors(bag as Record<string, string>),
        });
    };

    return (
        <AppLayout>
            <Head title="New post" />
            <div className="k-page grid max-w-[680px] gap-6 pt-8">
                <div className="flex items-center justify-between gap-4">
                    <h1 className="m-0 text-2xl font-semibold tracking-[-0.02em]">New post</h1>
                    <Link
                        href={club ? `/clubs/${club.slug}` : page ? `/pages/${page.slug}` : '/home'}
                        className="text-sm text-muted no-underline hover:text-fg"
                    >
                        Cancel
                    </Link>
                </div>

                {club ? (
                    <p className="m-0 flex items-center gap-2 text-sm text-muted" role="status">
                        <Icon name="users" size={15} />
                        Posting in{' '}
                        <Link href={`/clubs/${club.slug}`} className="k-link font-medium">
                            {club.name}
                        </Link>
                        {errors.club ? (
                            <span className="k-error" role="alert">
                                {errors.club}
                            </span>
                        ) : null}
                    </p>
                ) : null}
                {page ? (
                    <p className="m-0 flex items-center gap-2 text-sm text-muted" role="status">
                        <Icon name="globe" size={15} />
                        Posting as{' '}
                        <Link href={`/pages/${page.slug}`} className="k-link font-medium">
                            {page.name}
                        </Link>
                        {errors.page ? (
                            <span className="k-error" role="alert">
                                {errors.page}
                            </span>
                        ) : null}
                    </p>
                ) : null}
                <form onSubmit={submit} className="k-card grid gap-5 p-4 sm:p-5" noValidate>
                    <div className="grid grid-cols-[40px_minmax(0,1fr)] gap-3">
                        <Avatar src={me.avatar_url} name={me.name} size={40} />
                        <div className="grid gap-1.5">
                            <label htmlFor="post-body" className="sr-only">
                                What's on your mind?
                            </label>
                            <textarea
                                id="post-body"
                                className="k-textarea min-h-36 resize-y border-0 bg-transparent p-0 text-[17px] leading-relaxed shadow-none focus:shadow-none"
                                placeholder={
                                    series
                                        ? `What did you think of ${series.title}${episode ? ` episode ${episode}` : ''}?`
                                        : "What's on your mind?"
                                }
                                value={body}
                                onChange={(event) => setBody(event.target.value)}
                                aria-invalid={errors.body ? true : undefined}
                                aria-describedby="post-body-count"
                                autoFocus
                            />
                            <div className="flex items-center justify-between gap-3">
                                {errors.body ? (
                                    <span className="k-error" role="alert">
                                        {errors.body}
                                    </span>
                                ) : (
                                    <span />
                                )}
                                <span id="post-body-count" className="k-counter" data-state={counterState}>
                                    {left.toLocaleString()}
                                </span>
                            </div>
                        </div>
                    </div>

                    {pictures.length > 0 ? (
                        <div className="k-composer__tray">
                            {pictures.map((picture, index) => (
                                <div key={picture.preview} className="k-composer__thumb">
                                    <img src={picture.preview} alt="" />
                                    <button
                                        type="button"
                                        className="k-composer__remove"
                                        aria-label={`Remove picture ${index + 1}`}
                                        onClick={() =>
                                            setPictures((current) => current.filter((_, at) => at !== index))
                                        }
                                    >
                                        <Icon name="x" size={15} />
                                    </button>
                                    <label className="sr-only" htmlFor={`alt-${index}`}>
                                        Describe picture {index + 1}
                                    </label>
                                    <input
                                        id={`alt-${index}`}
                                        className="k-input h-9 text-sm"
                                        placeholder="Describe it (alt text)"
                                        maxLength={300}
                                        value={picture.alt}
                                        onChange={(event) =>
                                            setPictures((current) =>
                                                current.map((item, at) =>
                                                    at === index ? { ...item, alt: event.target.value } : item,
                                                ),
                                            )
                                        }
                                    />
                                </div>
                            ))}
                        </div>
                    ) : null}
                    {errors.photos ? (
                        <span className="k-error" role="alert">
                            {errors.photos}
                        </span>
                    ) : null}

                    <div className="k-divider" />

                    <SeriesPicker
                        series={series}
                        onChoose={(option) => {
                            setSeries(option);
                            chooseEpisode('');
                        }}
                        error={errors.series}
                    />

                    {series ? (
                        <div className="grid gap-1.5" style={seriesTheme(series.theme_colour)}>
                            <label className="k-label" htmlFor="post-episode">
                                Episode <span className="font-normal text-subtle">(optional)</span>
                            </label>
                            <select
                                id="post-episode"
                                className="k-select"
                                value={episode}
                                onChange={(event) => chooseEpisode(event.target.value)}
                                aria-invalid={errors.episode ? true : undefined}
                            >
                                <option value="">The whole series</option>
                                {Array.from({ length: series.episodes_count }, (_, at) => at + 1).map((number) => (
                                    <option key={number} value={number}>
                                        Episode {number}
                                    </option>
                                ))}
                            </select>
                            {errors.episode ? (
                                <span className="k-error" role="alert">
                                    {errors.episode}
                                </span>
                            ) : null}
                        </div>
                    ) : null}

                    <div className="flex items-start justify-between gap-4">
                        <div className="grid gap-0.5">
                            <span id="spoiler-label" className="text-sm font-medium">
                                Contains spoilers
                            </span>
                            <span className="text-xs text-muted">
                                {series
                                    ? `Covered for fans who haven't ${episode ? `seen episode ${episode}` : `finished ${series.title}`} yet.`
                                    : 'Covered for everyone until they choose to see it.'}
                            </span>
                        </div>
                        <button
                            type="button"
                            role="switch"
                            className="k-switch"
                            aria-checked={spoiler}
                            aria-labelledby="spoiler-label"
                            onClick={() => {
                                setSpoilerTouched(true);
                                setSpoiler(!spoiler);
                            }}
                        />
                    </div>

                    <div className="k-divider" />

                    <div className="flex items-center justify-between gap-3">
                        <input
                            ref={fileInput}
                            type="file"
                            accept="image/jpeg,image/png,image/webp,image/gif"
                            multiple
                            className="sr-only"
                            tabIndex={-1}
                            onChange={(event) => {
                                addFiles(event.target.files);
                                event.target.value = '';
                            }}
                        />
                        <Button
                            variant="ghost"
                            onClick={() => fileInput.current?.click()}
                            disabled={pictures.length >= limits.pictures}
                        >
                            <Icon name="image" size={18} />
                            {pictures.length > 0 ? `${pictures.length} of ${limits.pictures}` : 'Add pictures'}
                        </Button>
                        <Button type="submit" variant="primary" disabled={busy || empty || left < 0}>
                            {busy ? 'Posting…' : 'Post'}
                        </Button>
                    </div>
                </form>

                <p className="m-0 text-center text-xs text-subtle">
                    Pictures are re-saved without their camera data, so they never carry where they were taken.
                </p>
            </div>
        </AppLayout>
    );
}

/** Search the catalogue as you type, then keep the choice as a chip you can clear. */
function SeriesPicker({
    series,
    onChoose,
    error,
}: {
    series: SeriesOption | null;
    onChoose: (option: SeriesOption | null) => void;
    error?: string;
}) {
    const [query, setQuery] = useState('');
    const [options, setOptions] = useState<SeriesOption[]>([]);
    const [active, setActive] = useState(0);
    const listId = useId();

    useEffect(() => {
        if (query.trim().length < 2) {
            setOptions([]);
            return;
        }
        const controller = new AbortController();
        const timer = window.setTimeout(() => {
            fetch(`/create/series?q=${encodeURIComponent(query.trim())}`, {
                headers: { Accept: 'application/json' },
                signal: controller.signal,
            })
                .then((response) => (response.ok ? response.json() : []))
                .then((found: SeriesOption[]) => {
                    setOptions(found);
                    setActive(0);
                })
                .catch(() => undefined);
        }, 180);

        return () => {
            window.clearTimeout(timer);
            controller.abort();
        };
    }, [query]);

    if (series) {
        return (
            <div className="grid gap-1.5">
                <span className="k-label">About</span>
                <div className="flex items-center gap-2">
                    <span className="k-post__about" style={seriesTheme(series.theme_colour)}>
                        <span className="k-post__dot" aria-hidden="true" />
                        <span className="truncate">{series.title}</span>
                    </span>
                    <Button size="sm" variant="ghost" onClick={() => onChoose(null)}>
                        Change
                    </Button>
                </div>
            </div>
        );
    }

    const choose = (option: SeriesOption) => {
        onChoose(option);
        setQuery('');
        setOptions([]);
    };

    return (
        <div className="grid gap-1.5">
            <label className="k-label" htmlFor="post-series">
                About a series <span className="font-normal text-subtle">(optional)</span>
            </label>
            <div className="k-picker">
                <input
                    id="post-series"
                    type="search"
                    className="k-input k-input--search"
                    placeholder="Search series"
                    value={query}
                    autoComplete="off"
                    role="combobox"
                    aria-expanded={options.length > 0}
                    aria-controls={listId}
                    aria-activedescendant={options.length > 0 ? `${listId}-${active}` : undefined}
                    aria-invalid={error ? true : undefined}
                    onChange={(event) => setQuery(event.target.value)}
                    onKeyDown={(event) => {
                        if (options.length === 0) return;
                        if (event.key === 'ArrowDown') {
                            event.preventDefault();
                            setActive((at) => (at + 1) % options.length);
                        } else if (event.key === 'ArrowUp') {
                            event.preventDefault();
                            setActive((at) => (at - 1 + options.length) % options.length);
                        } else if (event.key === 'Enter') {
                            event.preventDefault();
                            choose(options[active]);
                        } else if (event.key === 'Escape') {
                            setOptions([]);
                        }
                    }}
                />
                {options.length > 0 ? (
                    <ul id={listId} role="listbox" className="k-picker__list">
                        {options.map((option, index) => (
                            <li key={option.slug} role="presentation">
                                <button
                                    type="button"
                                    id={`${listId}-${index}`}
                                    role="option"
                                    aria-selected={index === active}
                                    className="k-picker__option"
                                    onMouseEnter={() => setActive(index)}
                                    onClick={() => choose(option)}
                                >
                                    <span
                                        className="k-post__dot"
                                        style={seriesTheme(option.theme_colour)}
                                        aria-hidden="true"
                                    />
                                    <span className="min-w-0 flex-1 truncate">{option.title}</span>
                                    <span className="k-num shrink-0 text-xs text-subtle">
                                        {[option.year, `${option.episodes_count} ep`].filter(Boolean).join(' · ')}
                                    </span>
                                </button>
                            </li>
                        ))}
                    </ul>
                ) : null}
            </div>
            {error ? (
                <span className="k-error" role="alert">
                    {error}
                </span>
            ) : null}
        </div>
    );
}
