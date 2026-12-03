import { xsrfToken } from '@/realtime';
import type { Pulse } from '@/types/messages';

/**
 * Track D: the small requests a conversation makes without reloading the page (marking read,
 * "typing", the badge's pulse). They carry the session and the XSRF token like Inertia's own.
 */
export async function send(method: 'GET' | 'POST', url: string, body?: unknown): Promise<Response> {
    const init: RequestInit = {
        method,
        credentials: 'same-origin',
        headers: {
            Accept: 'application/json',
            ...(body === undefined ? {} : { 'Content-Type': 'application/json' }),
            'X-XSRF-TOKEN': xsrfToken(),
        },
    };
    if (method === 'POST' && body !== undefined) {
        init.body = JSON.stringify(body);
    }

    return fetch(url, init);
}

/** Fired on `window` when this tab has read something, so the header badge asks again at once. */
export const UNREAD_CHANGED = 'koma:unread-changed';

/** The badge's numbers, or null when the server can't be reached; the badge keeps what it had. */
export async function pulse(): Promise<Pulse | null> {
    try {
        const response = await send('GET', '/messages/pulse');

        return response.ok ? ((await response.json()) as Pulse) : null;
    } catch {
        return null;
    }
}

/**
 * For a form's `onHttpException`: a 429 becomes a sentence next to the form, with the wait the
 * server asked for, instead of Inertia's error dialog. Anything else keeps the default.
 */
export function tooFast(say: (message: string) => void) {
    return (response: { status: number; headers: Record<string, string> }): boolean | void => {
        if (response.status !== 429) return undefined;
        const wait = Number(response.headers['retry-after']);
        say(
            Number.isFinite(wait) && wait > 0
                ? `That's a lot at once. Try again in ${wait} second${wait === 1 ? '' : 's'}.`
                : "That's a lot at once. Try again in a minute.",
        );

        return false;
    };
}

/** For refreshes nobody asked for: when one fails, the page keeps what it shows and tries later. */
export const quietly = { onHttpException: () => false, onNetworkError: () => false } as const;

/**
 * An id for one message, sent with it so a retry after a lost answer is stored once. A new one is
 * made whenever the text changes.
 */
export function newClientId(): string {
    return crypto.randomUUID();
}

/** Whether a polling timer should ask now: not while the tab is hidden, since coming back catches up. */
export function inView(): boolean {
    return document.visibilityState === 'visible';
}

/** How long a disappearing timer is, in words. */
export function timerLabel(seconds: number | null): string {
    if (seconds === 86_400) return '24 hours';
    if (seconds === 604_800) return '7 days';

    return 'Off';
}
