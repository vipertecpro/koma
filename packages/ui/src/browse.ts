/**
 * Browse's links, shared by the website and the app: every list and filter is `/series` with query
 * parameters, written in one order and without defaults, so the same list always has the same
 * address (and `aria-current` can compare addresses).
 */
export type BrowseParams = Record<string, string | number | null | undefined>;

const ORDER = ['sort', 'status', 'format', 'origin', 'genre', 'letter', 'q', 'page'];

export function browseHref(params: BrowseParams, base = '/series'): string {
    const query = new URLSearchParams();
    for (const key of ORDER) {
        const value = params[key];
        if (value === null || value === undefined || value === '') continue;
        if ((key === 'sort' && value === 'popular') || (key === 'page' && Number(value) <= 1)) continue;
        query.set(key, String(value));
    }
    const text = query.toString();

    return text ? `${base}?${text}` : base;
}

/**
 * The address of the Browse list a page URL shows, written as `browseHref` writes it and without
 * the page number, or `null` off Browse. A menu link is current when its address equals this,
 * however the URL was spelled (`%20` or `+`, any order, page 2).
 */
export function currentBrowseHref(url: string, base = '/series'): string | null {
    const [path, search = ''] = url.split('?');
    if (path !== base) return null;

    return browseHref({ ...Object.fromEntries(new URLSearchParams(search)), page: null }, base);
}

/** "Donghua" or "Aeni" for a series made in China or Korea; nothing for Japan. */
export function originName(country: string | null | undefined): string | null {
    return country === 'CN' ? 'Donghua' : country === 'KR' ? 'Aeni' : null;
}

/**
 * For a sideways-scrolling row of chips: brings the current one (`aria-current="page"`) into
 * view, so on a phone "A to Z" or the letter M isn't hidden past the edge. Use it as the row's
 * `ref`; it runs when the row mounts, which is on every visit.
 */
export function revealCurrent(row: HTMLElement | null): void {
    const chip = row?.querySelector<HTMLElement>('[aria-current="page"]');
    if (!row || !chip) return;
    const left = chip.getBoundingClientRect().left - row.getBoundingClientRect().left + row.scrollLeft;
    if (left + chip.offsetWidth > row.scrollLeft + row.clientWidth) row.scrollLeft = left - 24;
}
