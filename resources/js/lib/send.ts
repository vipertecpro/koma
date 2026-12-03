import { http } from '@inertiajs/react';

/** A write that answers JSON, sent without a page visit so a long feed keeps its place. */
export class SendError extends Error {
    constructor(
        readonly status: number,
        readonly retryAfter: number | null,
    ) {
        super(status === 429 ? 'Too many at once' : `Request failed (${status || 'network'})`);
    }
}

/**
 * Sends through Inertia's own client, which carries the XSRF token, and parses the answer.
 * Throws `SendError` for anything but a 2xx, with the wait a 429 asked for.
 */
export async function send<T>(
    method: 'post' | 'put' | 'delete',
    url: string,
    data?: Record<string, unknown>,
): Promise<T> {
    let response;
    try {
        response = await http.getClient().request({ method, url, data, headers: { Accept: 'application/json' } });
    } catch (error) {
        const failed = (error as { response?: { status?: number; headers?: Record<string, string> } }).response;
        throw new SendError(failed?.status ?? 0, retryAfter(failed?.headers));
    }
    if (response.status < 200 || response.status >= 300) {
        throw new SendError(response.status, retryAfter(response.headers));
    }

    return JSON.parse(response.data) as T;
}

function retryAfter(headers: Record<string, string> | undefined): number | null {
    const seconds = Number(headers?.['retry-after']);
    return Number.isFinite(seconds) && seconds > 0 ? seconds : null;
}

/** What to tell someone whose write didn't go through. */
export function sendFailure(error: unknown): string {
    if (error instanceof SendError && error.status === 429) {
        return error.retryAfter
            ? `That's a lot at once. Try again in ${error.retryAfter} seconds.`
            : "That's a lot at once. Try again in a minute.";
    }
    if (error instanceof SendError && error.status === 404) {
        return 'This is no longer available.';
    }
    return "That didn't go through. Check your connection and try again.";
}
