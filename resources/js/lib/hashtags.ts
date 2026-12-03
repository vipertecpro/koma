/**
 * Reads post text the way `src/actions/hashtags.rs` and `src/actions/mentions.rs` do, so the
 * website links exactly the tags the server stored and the fans it told, and web addresses by the
 * same rule. Change them together.
 */
export type Segment =
    | { kind: 'text'; text: string }
    | { kind: 'url'; text: string }
    | { kind: 'tag'; text: string; tag: string }
    | { kind: 'mention'; text: string; handle: string };

const MAX_LENGTH = 50;
const MAX_PER_POST = 10;
const TAG_CHAR = /^[\p{Alphabetic}\p{N}_]$/u;
const LETTER = /\p{Alphabetic}/u;
const TRAILING = new Set(['.', ',', ':', ';', '!', '?', ')', ']']);
const URL_STOP = new Set(['<', '>', '"', "'"]);

const isTagChar = (c: string) => TAG_CHAR.test(c);
const joins = (c: string) => isTagChar(c) || c === '&';

// Mentions: handles are ASCII letters, digits, `_` and `.`, 3 to 30 of them.
const MAX_MENTIONS = 10;
const HANDLE_CHAR = /^[A-Za-z0-9_.]$/;
const mentionJoins = (c: string) => /^[\p{Alphabetic}\p{N}_.@＠&]$/u.test(c);

function urlLength(chars: string[], at: number): number {
    const starts = (prefix: string) => chars.slice(at, at + prefix.length).join('') === prefix;
    const scheme = starts('https://') ? 8 : starts('http://') ? 7 : 0;
    if (scheme === 0) return 0;

    let end = at + scheme;
    while (end < chars.length && !/\s/u.test(chars[end]) && !URL_STOP.has(chars[end])) end++;
    while (end > at + scheme && TRAILING.has(chars[end - 1])) end--;

    return end - at >= scheme + 2 ? end - at : 0;
}

export function segments(text: string): Segment[] {
    const chars = Array.from(text);
    const parts: Segment[] = [];
    const tags = new Set<string>();
    const mentions = new Set<string>();
    let plain = '';
    let at = 0;

    const flush = () => {
        if (plain) parts.push({ kind: 'text', text: plain });
        plain = '';
    };

    while (at < chars.length) {
        const url = urlLength(chars, at);
        if (url > 0) {
            flush();
            parts.push({ kind: 'url', text: chars.slice(at, at + url).join('') });
            at += url;
            continue;
        }

        const mentionOpens =
            (chars[at] === '@' || chars[at] === '＠') &&
            (at === 0 || !mentionJoins(chars[at - 1])) &&
            mentions.size < MAX_MENTIONS;
        if (mentionOpens) {
            let end = at + 1;
            while (end < chars.length && HANDLE_CHAR.test(chars[end])) end++;
            const run = end - at - 1;
            let last = end;
            while (last > at + 1 && chars[last - 1] === '.') last--;
            const handle = chars
                .slice(at + 1, last)
                .join('')
                .toLowerCase();
            if (handle.length >= 3 && handle.length <= 30 && run <= 30 && !mentions.has(handle)) {
                flush();
                mentions.add(handle);
                parts.push({ kind: 'mention', text: chars.slice(at, last).join(''), handle });
                at = last;
            } else {
                plain += chars.slice(at, end).join('');
                at = end;
            }
            continue;
        }

        const opens =
            (chars[at] === '#' || chars[at] === '＃') &&
            (at === 0 || !joins(chars[at - 1])) &&
            tags.size < MAX_PER_POST;
        if (!opens) {
            plain += chars[at];
            at++;
            continue;
        }

        let end = at + 1;
        while (end < chars.length && isTagChar(chars[end])) end++;
        const name = chars
            .slice(at + 1, end)
            .join('')
            .toLowerCase();
        const length = Array.from(name).length;
        if (length >= 1 && length <= MAX_LENGTH && LETTER.test(name)) {
            flush();
            tags.add(name);
            parts.push({ kind: 'tag', text: chars.slice(at, end).join(''), tag: name });
        } else {
            plain += chars.slice(at, Math.max(end, at + 1)).join('');
        }
        at = Math.max(end, at + 1);
    }
    flush();

    return parts;
}
