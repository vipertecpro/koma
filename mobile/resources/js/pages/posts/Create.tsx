import { Head, router, usePage } from '@inertiajs/react';
import { Button, Icon, seriesTheme } from '@koma/ui';
import { useEffect, useRef, useState } from 'react';
import type { FormEvent } from 'react';

import AppShell from '../../components/AppShell';
import type { SeriesCard, SharedProps } from '../../types';

const MAX_BODY = 2000;
const MAX_PICTURES = 4;
const MAX_BYTES = 10 * 1024 * 1024;

interface Picked {
    file: File;
    preview: string;
    alt: string;
}

/**
 * The phone's composer. Opened from an episode, it's already about that episode, with the
 * spoiler switch on; opened from Me, it's a post about anything.
 */
export default function Create({ series, episode }: { series: SeriesCard | null; episode: number | null }) {
    const { errors } = usePage<SharedProps & { errors: Record<string, string> }>().props;
    const [body, setBody] = useState('');
    const [pictures, setPictures] = useState<Picked[]>([]);
    const [spoiler, setSpoiler] = useState(episode !== null);
    const [tooBig, setTooBig] = useState<string | null>(null);
    const [busy, setBusy] = useState(false);
    const fileInput = useRef<HTMLInputElement>(null);
    const left = MAX_BODY - body.length;

    useEffect(() => () => pictures.forEach((picture) => URL.revokeObjectURL(picture.preview)), [pictures]);

    function addFiles(files: FileList | null) {
        if (!files) return;
        const chosen = Array.from(files).slice(0, MAX_PICTURES - pictures.length);
        const large = chosen.find((file) => file.size > MAX_BYTES);
        setTooBig(large ? `${large.name} is over 10 MB.` : null);
        if (large) return;
        setPictures((current) => [...current, ...chosen.map((file) => ({ file, preview: URL.createObjectURL(file), alt: '' }))]);
    }

    function submit(event: FormEvent) {
        event.preventDefault();
        const data = new FormData();
        data.append('body', body);
        pictures.forEach((picture) => {
            data.append('photos[]', picture.file);
            data.append('alts[]', picture.alt);
        });
        if (series) data.append('series', series.slug);
        if (series && episode) data.append('episode', String(episode));
        data.append('spoiler', spoiler ? '1' : '0');

        router.post('/posts', data, { onStart: () => setBusy(true), onFinish: () => setBusy(false) });
    }

    const error = errors?.body ?? errors?.photos ?? errors?.['photos.0'] ?? errors?.episode ?? errors?.series ?? errors?.api ?? tooBig;

    return (
        <AppShell title="New post" back={series && episode ? `/series/${series.slug}/episodes/${episode}` : '/me'}>
            <Head title="New post" />
            <form onSubmit={submit} className="k-card composer" noValidate>
                <div className="composer__row">
                    <label htmlFor="post-body" className="sr-only">
                        What's on your mind?
                    </label>
                    <textarea
                        id="post-body"
                        className="composer__text"
                        placeholder={series ? `What did you think of ${series.title}${episode ? ` episode ${episode}` : ''}?` : "What's on your mind?"}
                        value={body}
                        onChange={(event) => setBody(event.target.value)}
                        rows={6}
                        autoFocus
                    />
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
                                    onClick={() => setPictures((current) => current.filter((_, at) => at !== index))}
                                >
                                    <Icon name="x" size={15} />
                                </button>
                                <input
                                    className="k-input"
                                    aria-label={`Describe picture ${index + 1}`}
                                    placeholder="Describe it"
                                    maxLength={300}
                                    value={picture.alt}
                                    onChange={(event) =>
                                        setPictures((current) =>
                                            current.map((item, at) => (at === index ? { ...item, alt: event.target.value } : item)),
                                        )
                                    }
                                />
                            </div>
                        ))}
                    </div>
                ) : null}

                {series ? (
                    <p className="composer__about">
                        <span className="k-post__about" style={seriesTheme(series.theme_colour)}>
                            <span className="k-post__dot" aria-hidden="true" />
                            <span className="truncate">{series.title}</span>
                            {episode ? <span className="k-num">· Ep {episode}</span> : null}
                        </span>
                    </p>
                ) : null}

                <div className="composer__switch">
                    <span id="spoiler-label">
                        <b>Contains spoilers</b>
                        <span>{series ? 'Covered for fans who haven’t seen it yet.' : 'Covered until someone chooses to see it.'}</span>
                    </span>
                    <button
                        type="button"
                        role="switch"
                        className="k-switch"
                        aria-checked={spoiler}
                        aria-labelledby="spoiler-label"
                        onClick={() => setSpoiler(!spoiler)}
                    />
                </div>

                {error ? (
                    <p className="k-error" role="alert">
                        {error}
                    </p>
                ) : null}

                <div className="composer__actions">
                    <input
                        ref={fileInput}
                        type="file"
                        accept="image/*"
                        multiple
                        className="sr-only"
                        tabIndex={-1}
                        onChange={(event) => {
                            addFiles(event.target.files);
                            event.target.value = '';
                        }}
                    />
                    <Button variant="ghost" onClick={() => fileInput.current?.click()} disabled={pictures.length >= MAX_PICTURES}>
                        <Icon name="image" size={18} />
                        {pictures.length > 0 ? `${pictures.length}/${MAX_PICTURES}` : 'Pictures'}
                    </Button>
                    <span className="k-counter" data-state={left < 0 ? 'over' : left <= 100 ? 'near' : 'ok'}>
                        {left}
                    </span>
                    <Button type="submit" variant="primary" disabled={busy || left < 0 || (body.trim() === '' && pictures.length === 0)}>
                        {busy ? 'Posting…' : 'Post'}
                    </Button>
                </div>
            </form>
        </AppShell>
    );
}
