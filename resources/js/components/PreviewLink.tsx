import { Link, usePage } from '@inertiajs/react';
import { Portrait, Poster, formatCount, formatName } from '@koma/ui';
import type { CSSProperties, KeyboardEvent, PointerEvent, ReactNode } from 'react';
import { useCallback, useEffect, useId, useLayoutEffect, useRef, useState } from 'react';
import { createPortal } from 'react-dom';

import type { CharacterPreview, SeriesPreview, SharedProps } from '@/types';

type Kind = 'series' | 'character';
type Preview = { kind: 'series'; data: SeriesPreview } | { kind: 'character'; data: CharacterPreview };

/** How long a pointer rests on a link, or focus stays on it, before the card opens. */
const OPEN_AFTER = 450;
/** How long a finger holds a link before the card opens instead of the link. */
const HOLD_FOR = 500;
/** Room to cross from the link to the card without it closing. */
const CLOSE_AFTER = 180;

/** One fetch per card per page load; a card seen once opens at once the next time. */
const cache = new Map<string, Promise<Preview | null>>();

function load(kind: Kind, slug: string, viewer: number | null): Promise<Preview | null> {
    const url = `/previews/${kind === 'series' ? 'series' : 'characters'}/${encodeURIComponent(slug)}`;
    // Keyed by viewer too: after signing out and in on a shared browser, the next fan never
    // sees the last one's watchlist status (Fable review, finding 9).
    const key = `${viewer ?? 'guest'} ${url}`;
    let found = cache.get(key);
    if (!found) {
        found = fetch(url, { headers: { Accept: 'application/json' }, credentials: 'same-origin' })
            .then(async (response) => {
                if (!response.ok) {
                    // A 429 or a removed series: forget it so a later hover can try again.
                    cache.delete(key);
                    return null;
                }
                return { kind, data: await response.json() } as Preview;
            })
            .catch(() => {
                cache.delete(key);
                return null;
            });
        cache.set(key, found);
    }
    return found;
}

const WATCHLIST: Record<string, string> = {
    watching: 'Watching',
    completed: 'Completed',
    planned: 'Plan to watch',
    paused: 'Paused',
    dropped: 'Dropped',
};

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

/**
 * A link to a series or character that shows a small card when you rest on it (docs/15).
 *
 * Mouse: rest for a moment; the card stays while the pointer is on the link or the card.
 * Keyboard: the card opens when focus rests on the link and closes on blur or Escape.
 * Touch: hold the link; letting go then doesn't follow it, and a tap elsewhere closes the card.
 * The card is a tooltip the link points at with `aria-describedby`, so a screen reader reads it
 * as the link's description. It has no links of its own; the link itself is the way in.
 */
export function PreviewLink({
    kind,
    slug,
    href,
    className,
    style,
    children,
}: {
    kind: Kind;
    slug: string;
    href?: string;
    className?: string;
    style?: CSSProperties;
    children: ReactNode;
}) {
    const id = useId();
    const anchor = useRef<HTMLAnchorElement | null>(null);
    const timer = useRef<number | undefined>(undefined);
    const held = useRef(false);
    const viewer = usePage<SharedProps>().props.auth.user?.id ?? null;
    const [open, setOpen] = useState(false);
    const [preview, setPreview] = useState<Preview | null>(null);

    const clear = () => window.clearTimeout(timer.current);
    // Whether the card is still wanted when a slow first fetch comes back: the pointer may have
    // left in the meantime (Fable review, finding 7).
    const wanted = useRef(false);
    const fetchAndOpen = useCallback(() => {
        void load(kind, slug, viewer).then((found) => {
            if (!found || !wanted.current) return;
            setPreview(found);
            setOpen(true);
        });
    }, [kind, slug, viewer]);
    const show = useCallback(
        (after: number) => {
            clear();
            wanted.current = true;
            timer.current = window.setTimeout(fetchAndOpen, after);
        },
        [fetchAndOpen],
    );
    const hide = useCallback((after = 0) => {
        clear();
        timer.current = window.setTimeout(() => {
            wanted.current = false;
            setOpen(false);
        }, after);
    }, []);

    useEffect(
        () => () => {
            wanted.current = false;
            clear();
        },
        [],
    );

    // Escape closes it from anywhere; a tap or click outside the link and card closes it too.
    useEffect(() => {
        if (!open) return;
        const onKey = (event: globalThis.KeyboardEvent) => {
            if (event.key === 'Escape') hide();
        };
        const onDown = (event: globalThis.PointerEvent) => {
            const target = event.target as Node;
            if (anchor.current?.contains(target) || document.getElementById(id)?.contains(target)) return;
            hide();
        };
        document.addEventListener('keydown', onKey);
        document.addEventListener('pointerdown', onDown);
        return () => {
            document.removeEventListener('keydown', onKey);
            document.removeEventListener('pointerdown', onDown);
        };
    }, [open, hide, id]);

    const onPointerEnter = (event: PointerEvent) => {
        if (event.pointerType === 'mouse') show(OPEN_AFTER);
    };
    const onPointerLeave = (event: PointerEvent) => {
        if (event.pointerType === 'mouse') hide(CLOSE_AFTER);
    };
    const onPointerDown = (event: PointerEvent) => {
        if (event.pointerType !== 'touch') return;
        held.current = false;
        clear();
        wanted.current = true;
        timer.current = window.setTimeout(() => {
            held.current = true;
            fetchAndOpen();
        }, HOLD_FOR);
    };
    const onPointerUp = (event: PointerEvent) => {
        if (event.pointerType === 'touch' && !held.current) clear();
    };
    const onFocus = () => {
        // Only keyboard focus: a click focuses the link too, and that click is already going.
        if (anchor.current?.matches(':focus-visible')) show(OPEN_AFTER);
    };
    const onKeyDown = (event: KeyboardEvent) => {
        if (event.key === 'Escape' && open) {
            event.stopPropagation();
            hide();
        }
    };

    return (
        <>
            <Link
                ref={anchor}
                href={href ?? `/${kind === 'series' ? 'series' : 'characters'}/${slug}`}
                className={className}
                style={style}
                aria-describedby={open ? id : undefined}
                onPointerEnter={onPointerEnter}
                onPointerLeave={onPointerLeave}
                onPointerDown={onPointerDown}
                onPointerUp={onPointerUp}
                onPointerCancel={() => clear()}
                onFocus={onFocus}
                onBlur={() => hide()}
                onKeyDown={onKeyDown}
                onContextMenu={(event) => {
                    if (held.current) event.preventDefault();
                }}
                onClick={(event) => {
                    // A hold showed the card; letting go shouldn't also leave the page.
                    if (held.current) {
                        event.preventDefault();
                        held.current = false;
                    }
                }}
            >
                {children}
            </Link>
            {open && preview && typeof document !== 'undefined'
                ? createPortal(
                      <Card
                          id={id}
                          anchor={anchor.current}
                          preview={preview}
                          onPointerEnter={() => clear()}
                          onPointerLeave={() => hide(CLOSE_AFTER)}
                      />,
                      document.body,
                  )
                : null}
        </>
    );
}

function Card({
    id,
    anchor,
    preview,
    onPointerEnter,
    onPointerLeave,
}: {
    id: string;
    anchor: HTMLElement | null;
    preview: Preview;
    onPointerEnter: () => void;
    onPointerLeave: () => void;
}) {
    const card = useRef<HTMLDivElement | null>(null);
    const [place, setPlace] = useState<{ top: number; left: number; above: boolean } | null>(null);

    // Below the link when there's room, above it when there isn't; never past either edge.
    useLayoutEffect(() => {
        if (!anchor || !card.current) return;
        const link = anchor.getBoundingClientRect();
        const box = card.current.getBoundingClientRect();
        const gap = 8;
        const above = link.bottom + gap + box.height > window.innerHeight && link.top - gap - box.height > 0;
        const top = above ? link.top - gap - box.height : link.bottom + gap;
        const left = Math.min(Math.max(gap, link.left), window.innerWidth - box.width - gap);
        setPlace({ top, left: Math.max(gap, left), above });
    }, [anchor, preview]);

    return (
        <div
            ref={card}
            id={id}
            role="tooltip"
            className="k-preview"
            data-above={place?.above || undefined}
            style={place ? { top: place.top, left: place.left } : { top: 0, left: 0, visibility: 'hidden' }}
            onPointerEnter={onPointerEnter}
            onPointerLeave={onPointerLeave}
        >
            {preview.kind === 'series' ? (
                <SeriesBody preview={preview.data} />
            ) : (
                <CharacterBody preview={preview.data} />
            )}
        </div>
    );
}

function SeriesBody({ preview }: { preview: SeriesPreview }) {
    const { series } = preview;
    const facts = [formatName(series.format), series.year, series.studio].filter(Boolean).join(' · ');
    const tags = [...series.genres.slice(0, 3), ...preview.tags].slice(0, 5);

    return (
        <div className="k-preview__body">
            <div className="k-preview__picture">
                <Poster
                    id={series.id}
                    title={series.title}
                    native={series.title_native}
                    src={series.cover_url}
                    colour={series.theme_colour}
                />
            </div>
            <div className="k-preview__text">
                <strong className="k-preview__title">{series.title}</strong>
                {series.title_native ? <span className="k-preview__native font-jp">{series.title_native}</span> : null}
                <span className="k-preview__facts">
                    {series.status === 'airing' ? <span className="k-chip k-chip--airing">Airing</span> : null}
                    {series.status === 'upcoming' ? <span className="k-chip">Upcoming</span> : null}
                    {facts}
                </span>
                {tags.length ? (
                    <span className="k-preview__tags">
                        {tags.map((tag) => (
                            <span key={tag} className="k-chip">
                                {tag}
                            </span>
                        ))}
                    </span>
                ) : null}
                {preview.watchlist ? (
                    <span className="k-preview__mine">
                        On your list · {WATCHLIST[preview.watchlist] ?? preview.watchlist}
                    </span>
                ) : null}
            </div>
        </div>
    );
}

function CharacterBody({ preview }: { preview: CharacterPreview }) {
    const { character } = preview;

    return (
        <div className="k-preview__body">
            <div className="k-preview__picture">
                <Portrait name={character.name} native={character.name_native} src={character.image_url} />
            </div>
            <div className="k-preview__text">
                <strong className="k-preview__title">{character.name}</strong>
                {character.name_native ? (
                    <span className="k-preview__native font-jp">{character.name_native}</span>
                ) : null}
                {preview.series ? <span className="k-preview__facts">{preview.series.title}</span> : null}
                <span className="k-preview__facts">
                    {preview.birthday
                        ? `Birthday ${preview.birthday[1]} ${MONTHS[preview.birthday[0] - 1] ?? ''}`
                        : null}
                    {preview.birthday && preview.fans ? ' · ' : null}
                    {preview.fans ? (
                        <>
                            <span className="k-num">{formatCount(preview.fans)}</span>{' '}
                            {preview.fans === 1 ? 'fan' : 'fans'} call them <span className="font-jp">推し</span>
                        </>
                    ) : null}
                </span>
                {preview.mine ? (
                    <span className="k-preview__mine">
                        Your <span className="font-jp">推し</span>
                    </span>
                ) : null}
            </div>
        </div>
    );
}
