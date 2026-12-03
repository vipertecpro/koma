import { socketId } from '@inertiajs/react';
import { configureRealtime, realtime } from '@koma/ui';
import type { ChannelAuth, RealtimeConfig } from '@koma/ui';

/**
 * Starts the page's realtime connection for the signed-in fan, from the settings
 * HandleInertiaRequests shares, and closes it when they sign out. Subscriptions are signed by
 * `POST /broadcasting/auth` with the session, as any other request from the page.
 */
let started: string | null = null;

export function startRealtime(config: RealtimeConfig | null | undefined, userId: number | null): void {
    const key = config && userId ? JSON.stringify([config, userId]) : null;
    if (key === started) {
        return;
    }
    started = key;
    configureRealtime(config && userId ? { ...config, authorize } : null);
}

async function authorize(socketIdValue: string, channel: string): Promise<ChannelAuth> {
    const response = await fetch('/broadcasting/auth', {
        method: 'POST',
        credentials: 'same-origin',
        headers: {
            Accept: 'application/json',
            'Content-Type': 'application/json',
            'X-XSRF-TOKEN': xsrfToken(),
        },
        body: JSON.stringify({ socket_id: socketIdValue, channel_name: channel }),
    });
    if (!response.ok) {
        throw new Error(`The subscription to ${channel} was refused (${response.status}).`);
    }

    return (await response.json()) as ChannelAuth;
}

/** The XSRF cookie Laravel sets, for requests made with `fetch`. */
export function xsrfToken(): string {
    const cookie = document.cookie.split('; ').find((part) => part.startsWith('XSRF-TOKEN='));

    return cookie ? decodeURIComponent(cookie.slice('XSRF-TOKEN='.length)) : '';
}

// Requests from this tab carry its socket ID, so a broadcast `to_others` skips the tab that caused it.
socketId.resolveUsing(() => realtime()?.socketId ?? null);
