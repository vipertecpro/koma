import { useEffect, useRef, useState } from 'react';

import { Realtime } from './realtime';
import type { Channel, ConnectionState, RealtimeOptions } from './realtime';

/**
 * React's way into the realtime client: one connection per page, shared by every component, and
 * channels counted so the last component to leave one unsubscribes. Pages that show live data
 * should also refetch in `useResume`, because a phone drops sockets while an app is in the
 * background and signals sent meanwhile are gone.
 */

let client: Realtime | null = null;
const holders = new Map<string, number>();

/** Starts (or replaces) the page's connection. `null` closes it, such as after signing out. */
export function configureRealtime(options: RealtimeOptions | null): Realtime | null {
    client?.disconnect();
    holders.clear();
    client = options ? new Realtime(options) : null;
    client?.connect();

    return client;
}

export function realtime(): Realtime | null {
    return client;
}

/**
 * Subscribes to `name` (a full channel name such as `private-users.7`) while the component is
 * mounted, calling `events[event]` for each event. Pass `null` to subscribe to nothing.
 */
export function useChannel(name: string | null, events: Record<string, (data: unknown) => void>): Channel | null {
    const latest = useRef(events);
    latest.current = events;
    const [channel, setChannel] = useState<Channel | null>(null);
    const keys = Object.keys(events).sort().join(',');

    useEffect(() => {
        const connection = client;
        if (!connection || !name) {
            return undefined;
        }
        const joined = connection.subscribe(name);
        holders.set(name, (holders.get(name) ?? 0) + 1);
        const unbind = keys
            .split(',')
            .filter(Boolean)
            .map((event) => joined.bind(event, (data) => latest.current[event]?.(data)));
        setChannel(joined);

        return () => {
            unbind.forEach((off) => off());
            const left = (holders.get(name) ?? 1) - 1;
            if (left <= 0) {
                holders.delete(name);
                connection.unsubscribe(name);
            } else {
                holders.set(name, left);
            }
            setChannel(null);
        };
    }, [name, keys]);

    return channel;
}

export function useConnectionState(): ConnectionState {
    const [state, setState] = useState<ConnectionState>(client?.state ?? 'idle');

    useEffect(() => {
        setState(client?.state ?? 'idle');

        return client?.onState(setState);
    }, []);

    return state;
}

/**
 * Whether signals on `channel` are arriving now: connected, and the channel subscribed. A
 * connection can be up while a channel's signature failed, so pages that rely on signals check
 * this, not the connection, and poll whenever it's false.
 */
export function useSubscribed(channel: Channel | null): boolean {
    const state = useConnectionState();
    const [subscribed, setSubscribed] = useState(channel?.subscribed ?? false);

    useEffect(() => {
        setSubscribed(channel?.subscribed ?? false);
        if (!channel) {
            return undefined;
        }
        const offs = [
            channel.bind('subscribed', () => setSubscribed(true)),
            channel.bind('subscription_error', () => setSubscribed(false)),
        ];

        return () => offs.forEach((off) => off());
    }, [channel, state]);

    return state === 'connected' && subscribed;
}

/**
 * Runs `callback` when the page comes back into view after being hidden, and reconnects at once
 * rather than waiting out the backoff. Pages refetch here what they may have missed.
 */
export function useResume(callback: () => void): void {
    const latest = useRef(callback);
    latest.current = callback;

    useEffect(() => {
        if (typeof document === 'undefined') {
            return undefined;
        }
        let hiddenAt = 0;
        const changed = () => {
            if (document.visibilityState === 'hidden') {
                hiddenAt = Date.now();
                return;
            }
            client?.reconnect();
            // A glance at another tab isn't worth a refetch; a few seconds away might be.
            if (hiddenAt && Date.now() - hiddenAt > 3000) {
                latest.current();
            }
            hiddenAt = 0;
        };
        document.addEventListener('visibilitychange', changed);

        return () => document.removeEventListener('visibilitychange', changed);
    }, []);
}
