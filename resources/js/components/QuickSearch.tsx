import { router } from '@inertiajs/react';
import { formatCount } from '@koma/ui';
import type { FocusEvent, KeyboardEvent } from 'react';
import { useEffect, useId, useMemo, useRef, useState } from 'react';

import type { SearchResults } from '@/types';

/** Wait this long after the last key before asking; fast typists send one request, not ten. */
const DEBOUNCE = 200;
const MIN_CHARS = 2;

interface Option {
    key: string;
    group: 'Series' | 'Characters' | 'Fans' | 'Tags' | null;
    href: string;
    label: string;
    meta: string | null;
    picture: string | null;
    round: boolean;
}

type State =
    | { status: 'idle' }
    | { status: 'loading' }
    | { status: 'done'; options: Option[] }
    | { status: 'slow' }
    | { status: 'failed' };

function searchHref(q: string): string {
    return `/search?${new URLSearchParams({ q }).toString()}`;
}

function toOptions(results: SearchResults): Option[] {
    const options: Option[] = [
        ...results.series.items.map((series) => ({
            key: `s:${series.slug}`,
            group: 'Series' as const,
            href: `/series/${series.slug}`,
            label: series.title,
            meta: [series.title_native, series.year].filter(Boolean).join(' · ') || null,
            picture: series.cover_url,
            round: false,
        })),
        ...results.characters.items.map((character) => ({
            key: `c:${character.slug}`,
            group: 'Characters' as const,
            href: `/characters/${character.slug}`,
            label: character.name,
            meta: character.series,
            picture: character.image_url,
            round: true,
        })),
        ...results.fans.items.map((fan) => ({
            key: `f:${fan.handle}`,
            group: 'Fans' as const,
            href: `/@${fan.handle}`,
            label: fan.name,
            meta: `@${fan.handle}`,
            picture: fan.avatar_url,
            round: true,
        })),
        ...results.tags.items.map((tag) => ({
            key: `t:${tag.name}`,
            group: 'Tags' as const,
            href: `/tags/${encodeURIComponent(tag.name)}`,
            label: `#${tag.name}`,
            meta: `${formatCount(tag.posts_count)} ${tag.posts_count === 1 ? 'post' : 'posts'}`,
            picture: null,
            round: false,
        })),
    ];
    options.push({
        key: 'all',
        group: null,
        href: searchHref(results.q),
        label: `See all results for “${results.q}”`,
        meta: null,
        picture: null,
        round: false,
    });
    return options;
}

/**
 * The header's search box (docs/15). As you type it asks `/search/quick` for a few of each kind
 * and lists them under the box; arrow keys move through them, Enter opens one, Escape closes the
 * list. Enter with nothing picked, or no script at all, opens the full search page.
 *
 * It's the ARIA 1.2 combobox pattern: focus stays in the input, and `aria-activedescendant`
 * tells a screen reader which option the arrows are on.
 */
export default function QuickSearch() {
    const id = useId();
    const input = useRef<HTMLInputElement | null>(null);
    const request = useRef<AbortController | null>(null);
    const memo = useRef(new Map<string, Option[]>());
    const [q, setQ] = useState('');
    const [state, setState] = useState<State>({ status: 'idle' });
    const [open, setOpen] = useState(false);
    const [active, setActive] = useState(-1);

    const term = q.trim();
    const options = state.status === 'done' ? state.options : [];

    useEffect(() => {
        request.current?.abort();
        setActive(-1);
        if (term.length < MIN_CHARS) {
            setState({ status: 'idle' });
            return;
        }
        const known = memo.current.get(term.toLowerCase());
        if (known) {
            setState({ status: 'done', options: known });
            return;
        }
        setState({ status: 'loading' });
        const controller = new AbortController();
        request.current = controller;
        const timer = window.setTimeout(async () => {
            try {
                const response = await fetch(`/search/quick?${new URLSearchParams({ q: term }).toString()}`, {
                    headers: { Accept: 'application/json' },
                    credentials: 'same-origin',
                    signal: controller.signal,
                });
                if (response.status === 429) {
                    setState({ status: 'slow' });
                    return;
                }
                if (!response.ok) throw new Error(String(response.status));
                const found = toOptions((await response.json()) as SearchResults);
                memo.current.set(term.toLowerCase(), found);
                setState({ status: 'done', options: found });
            } catch (error) {
                if ((error as Error).name !== 'AbortError') setState({ status: 'failed' });
            }
        }, DEBOUNCE);
        return () => {
            window.clearTimeout(timer);
            controller.abort();
        };
    }, [term]);

    const visit = (href: string) => {
        setOpen(false);
        input.current?.blur();
        router.visit(href);
    };

    const onKeyDown = (event: KeyboardEvent<HTMLInputElement>) => {
        // Enter and the arrows belong to the input method while Japanese text is being converted
        // (Fable review, finding 8).
        if (event.nativeEvent.isComposing || event.keyCode === 229) return;
        if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
            if (!options.length) return;
            event.preventDefault();
            setOpen(true);
            const last = options.length - 1;
            setActive((current) =>
                event.key === 'ArrowDown' ? (current >= last ? 0 : current + 1) : current <= 0 ? last : current - 1,
            );
            return;
        }
        if (event.key === 'Escape') {
            if (open && term) {
                event.preventDefault();
                setOpen(false);
                setActive(-1);
            } else {
                setQ('');
            }
            return;
        }
        if (event.key === 'Enter') {
            event.preventDefault();
            const picked = open ? options[active] : undefined;
            if (picked) visit(picked.href);
            else if (term.length >= MIN_CHARS) visit(searchHref(term));
        }
    };

    const onBlur = (event: FocusEvent<HTMLDivElement>) => {
        if (!event.currentTarget.contains(event.relatedTarget as Node | null)) setOpen(false);
    };

    const groups = useMemo(() => {
        const list: { name: Option['group']; items: { option: Option; index: number }[] }[] = [];
        options.forEach((option, index) => {
            const last = list[list.length - 1];
            if (last && last.name === option.group) last.items.push({ option, index });
            else list.push({ name: option.group, items: [{ option, index }] });
        });
        return list;
    }, [options]);

    const showList = open && term.length >= MIN_CHARS && state.status !== 'idle';
    const found = options.length - 1;
    const status =
        state.status === 'loading'
            ? 'Searching…'
            : state.status === 'failed'
              ? 'Search isn’t answering. Press Enter for the full search.'
              : state.status === 'slow'
                ? 'That was a lot of searching. Try again in a moment.'
                : state.status === 'done'
                  ? found > 0
                      ? `${found} ${found === 1 ? 'match' : 'matches'}. Use the arrow keys to move through them.`
                      : 'Nothing matches yet.'
                  : '';

    return (
        <div className="k-quick ml-auto hidden w-full max-w-72 lg:block" onBlur={onBlur}>
            <form
                action="/search"
                method="get"
                role="search"
                onSubmit={(event) => {
                    event.preventDefault();
                    if (term.length >= MIN_CHARS) visit(searchHref(term));
                }}
            >
                <label htmlFor={`${id}-input`} className="sr-only">
                    Search series, characters, fans and tags
                </label>
                <input
                    ref={input}
                    id={`${id}-input`}
                    name="q"
                    type="search"
                    autoComplete="off"
                    spellCheck={false}
                    maxLength={100}
                    placeholder="Search Koma"
                    className="k-input k-input--search h-9 text-sm"
                    role="combobox"
                    aria-expanded={showList}
                    aria-controls={`${id}-list`}
                    aria-autocomplete="list"
                    aria-activedescendant={showList && active >= 0 ? `${id}-option-${active}` : undefined}
                    value={q}
                    onChange={(event) => {
                        setQ(event.target.value);
                        setOpen(true);
                    }}
                    onFocus={() => setOpen(true)}
                    onKeyDown={onKeyDown}
                />
            </form>
            <span className="sr-only" role="status" aria-live="polite">
                {showList ? status : ''}
            </span>
            <div className="k-quick__panel" hidden={!showList}>
                {state.status === 'done' ? (
                    <ul id={`${id}-list`} role="listbox" aria-label="Search suggestions" className="k-quick__list">
                        {groups.map((group) => (
                            <li key={group.name ?? 'all'} role="presentation">
                                {group.name ? (
                                    <span
                                        className="k-quick__group"
                                        id={`${id}-group-${group.name}`}
                                        aria-hidden="true"
                                    >
                                        {group.name}
                                    </span>
                                ) : null}
                                <ul role="group" aria-label={group.name ?? 'Everything'} className="k-quick__items">
                                    {group.items.map(({ option, index }) => (
                                        <li
                                            key={option.key}
                                            id={`${id}-option-${index}`}
                                            role="option"
                                            aria-selected={index === active}
                                            className="k-quick__option"
                                            data-all={option.group ? undefined : ''}
                                            onMouseDown={(event) => event.preventDefault()}
                                            onMouseEnter={() => setActive(index)}
                                            onClick={() => visit(option.href)}
                                        >
                                            {option.group && option.group !== 'Tags' ? (
                                                <span
                                                    className="k-quick__picture"
                                                    data-round={option.round || undefined}
                                                >
                                                    {option.picture ? (
                                                        <img
                                                            src={option.picture}
                                                            alt=""
                                                            loading="lazy"
                                                            referrerPolicy="no-referrer"
                                                        />
                                                    ) : null}
                                                </span>
                                            ) : null}
                                            <span className="k-quick__text">
                                                <span className="k-quick__label">{option.label}</span>
                                                {option.meta ? (
                                                    <span className="k-quick__meta">{option.meta}</span>
                                                ) : null}
                                            </span>
                                        </li>
                                    ))}
                                </ul>
                            </li>
                        ))}
                    </ul>
                ) : (
                    <p className="k-quick__status" id={`${id}-list`}>
                        {status}
                    </p>
                )}
            </div>
        </div>
    );
}
