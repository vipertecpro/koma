import { afterEach, beforeEach, describe, expect, it, vi } from 'vite-plus/test';

import { Realtime } from './realtime';
import type { SocketLike } from './realtime';

class FakeSocket implements SocketLike {
    readyState = 0;
    sent: Record<string, unknown>[] = [];
    closedWith: number | undefined;
    onopen: ((event: unknown) => void) | null = null;
    onmessage: ((event: { data: unknown }) => void) | null = null;
    onclose: ((event: { code: number }) => void) | null = null;
    onerror: ((event: unknown) => void) | null = null;

    constructor(readonly url: string) {}

    send(data: string): void {
        this.sent.push(JSON.parse(data));
    }

    close(code?: number): void {
        this.closedWith = code;
        this.readyState = 3;
    }

    /** The server's side: frames arrive with their data JSON-encoded, as Pusher sends them. */
    receive(event: string, data: unknown, channel?: string, extra: Record<string, unknown> = {}): void {
        this.readyState = 1;
        this.onmessage?.({ data: JSON.stringify({ event, channel, data: JSON.stringify(data), ...extra }) });
    }

    establish(socketId = '123.456', activityTimeout = 30): void {
        this.receive('pusher:connection_established', { socket_id: socketId, activity_timeout: activityTimeout });
    }

    serverClose(code: number): void {
        this.readyState = 3;
        this.onclose?.({ code });
    }

    events(): string[] {
        return this.sent.map((frame) => String(frame.event));
    }
}

function setup(
    authorize = vi.fn(async (socketId: string, channel: string) => ({ auth: `key:${socketId}:${channel}` })),
) {
    const sockets: FakeSocket[] = [];
    const client = new Realtime({
        key: 'koma-key',
        host: 'ws.koma.test',
        port: 443,
        scheme: 'https',
        authorize,
        socket: (url) => {
            const socket = new FakeSocket(url);
            sockets.push(socket);
            return socket;
        },
        random: () => 0.5,
    });

    return { client, sockets, authorize, last: () => sockets[sockets.length - 1] };
}

beforeEach(() => {
    vi.useFakeTimers();
});

afterEach(() => {
    vi.useRealTimers();
});

describe('Realtime', () => {
    it('connects to the app path with the protocol version and learns its socket id', () => {
        const { client, last } = setup();
        const states: string[] = [];
        client.onState((state) => states.push(state));

        client.connect();
        expect(last().url).toBe('wss://ws.koma.test:443/app/koma-key?protocol=7&client=koma&version=1&flash=false');
        last().establish('42.7');

        expect(client.socketId).toBe('42.7');
        expect(states).toEqual(['connecting', 'connected']);
    });

    it('signs private channels with the app and subscribes with the grant', async () => {
        const { client, last, authorize } = setup();
        client.connect();
        last().establish('1.2');

        const channel = client.subscribe('private-users.7');
        await vi.waitFor(() => expect(last().events()).toContain('pusher:subscribe'));

        expect(authorize).toHaveBeenCalledWith('1.2', 'private-users.7');
        expect(last().sent[0]).toEqual({
            event: 'pusher:subscribe',
            data: { channel: 'private-users.7', auth: 'key:1.2:private-users.7' },
        });

        const received: unknown[] = [];
        channel.bind('MessageSent', (data) => received.push(data));
        last().receive('pusher_internal:subscription_succeeded', {}, 'private-users.7');
        last().receive('MessageSent', { conversation_id: 3 }, 'private-users.7');
        last().receive('MessageSent', { conversation_id: 4 }, 'private-users.8');

        expect(channel.subscribed).toBe(true);
        expect(received).toEqual([{ conversation_id: 3 }]);
    });

    it('subscribes to public channels without asking the app', async () => {
        const { client, last, authorize } = setup();
        client.connect();
        last().establish();
        client.subscribe('announcements');
        await vi.waitFor(() => expect(last().events()).toContain('pusher:subscribe'));

        expect(authorize).not.toHaveBeenCalled();
    });

    it('reports a refused grant on the channel and sends nothing', async () => {
        const { client, last } = setup(vi.fn(async () => Promise.reject(new Error('403'))));
        client.connect();
        last().establish();
        const errors: unknown[] = [];
        const channel = client.subscribe('private-users.8');
        channel.bind('subscription_error', (error) => errors.push(error));

        await vi.waitFor(() => expect(errors).toHaveLength(1));
        expect(last().sent).toEqual([]);
        // What `useSubscribed` reads: a refused grant (such as the 403 the server gives while
        // realtime has no credentials) leaves the channel unsubscribed, so pages keep polling.
        expect(channel.subscribed).toBe(false);
    });

    it('tracks presence members and stamps whispers with the sender the server names', async () => {
        const { client, last } = setup(vi.fn(async () => ({ auth: 'key:sig', channel_data: '{"user_id":"1"}' })));
        client.connect();
        last().establish();
        const channel = client.subscribe('presence-conversations.5');
        await vi.waitFor(() => expect(last().events()).toContain('pusher:subscribe'));
        expect(last().sent[0].data).toMatchObject({ channel_data: '{"user_id":"1"}' });

        const lists: unknown[] = [];
        const typing: unknown[] = [];
        channel.bind('members', (members) => lists.push(members));
        channel.bind('client-typing', (data) => typing.push(data));
        last().receive(
            'pusher_internal:subscription_succeeded',
            { presence: { ids: ['1', '2'], hash: { 1: { handle: 'aki' }, 2: { handle: 'ren' } }, count: 2 } },
            'presence-conversations.5',
        );
        last().receive(
            'pusher_internal:member_added',
            { user_id: '3', user_info: { handle: 'mio' } },
            'presence-conversations.5',
        );
        last().receive('pusher_internal:member_removed', { user_id: '2' }, 'presence-conversations.5');
        last().onmessage?.({
            data: JSON.stringify({
                event: 'client-typing',
                channel: 'presence-conversations.5',
                data: { user_id: '999' },
                user_id: '3',
            }),
        });

        expect([...channel.members.keys()]).toEqual(['1', '3']);
        expect(lists).toHaveLength(3);
        expect(typing).toEqual([{ user_id: '3' }]);

        channel.whisper('typing');
        expect(last().sent.at(-1)).toEqual({ event: 'client-typing', channel: 'presence-conversations.5', data: {} });
    });

    it('answers pings, and pings a quiet line then drops it when nothing answers', () => {
        const { client, last, sockets } = setup();
        client.connect();
        last().establish('1.1', 30);

        last().receive('pusher:ping', {});
        expect(last().events()).toEqual(['pusher:pong']);

        vi.advanceTimersByTime(30_000);
        expect(last().events()).toEqual(['pusher:pong', 'pusher:ping']);

        vi.advanceTimersByTime(30_000);
        expect(sockets[0].closedWith).toBe(4201);
        expect(client.state).toBe('unavailable');

        vi.advanceTimersByTime(1_000);
        expect(sockets).toHaveLength(2);
    });

    it('backs off between reconnects, resubscribes and signs again with the new socket id', async () => {
        const { client, last, sockets, authorize } = setup();
        client.connect();
        last().establish('1.1');
        client.subscribe('private-users.7');
        await vi.waitFor(() => expect(authorize).toHaveBeenCalledTimes(1));

        last().serverClose(1006);
        expect(client.state).toBe('unavailable');
        vi.advanceTimersByTime(749);
        expect(sockets).toHaveLength(1);
        vi.advanceTimersByTime(1);
        expect(sockets).toHaveLength(2);

        last().serverClose(1006);
        vi.advanceTimersByTime(1_499);
        expect(sockets).toHaveLength(2);
        vi.advanceTimersByTime(1);
        expect(sockets).toHaveLength(3);

        last().establish('2.2');
        await vi.waitFor(() => expect(authorize).toHaveBeenLastCalledWith('2.2', 'private-users.7'));
        expect(client.state).toBe('connected');
    });

    it('stops for good when the server refuses the application', () => {
        const { client, last, sockets } = setup();
        client.connect();
        last().receive('pusher:error', { code: 4001, message: 'Application does not exist' });

        expect(client.state).toBe('failed');
        vi.advanceTimersByTime(60_000);
        expect(sockets).toHaveLength(1);
    });

    it('asks the app to sign again after a passing failure, with backoff', async () => {
        const authorize = vi
            .fn(async (socketId: string, channel: string) => ({ auth: `key:${socketId}:${channel}` }))
            .mockRejectedValueOnce(new Error('429'))
            .mockRejectedValueOnce(new Error('network'));
        const { client, last } = setup(authorize);
        client.connect();
        last().establish('1.2');
        const errors: unknown[] = [];
        client.subscribe('private-users.7').bind('subscription_error', (error) => errors.push(error));

        await vi.waitFor(() => expect(errors).toHaveLength(1));
        await vi.advanceTimersByTimeAsync(1_000);
        await vi.waitFor(() => expect(errors).toHaveLength(2));
        expect(last().sent).toEqual([]);

        await vi.advanceTimersByTimeAsync(2_000);
        await vi.waitFor(() => expect(last().events()).toContain('pusher:subscribe'));
        expect(authorize).toHaveBeenCalledTimes(3);
    });

    it('stops asking when the connection it signed for is gone', async () => {
        const authorize = vi.fn(async () => Promise.reject(new Error('403')));
        const { client, last } = setup(authorize);
        client.connect();
        last().establish('1.2');
        client.subscribe('private-users.7');
        await vi.waitFor(() => expect(authorize).toHaveBeenCalledTimes(1));

        client.unsubscribe('private-users.7');
        await vi.advanceTimersByTimeAsync(60_000);
        expect(authorize).toHaveBeenCalledTimes(1);
    });

    it('reconnects at once when asked, as when an app comes back to the front', () => {
        const { client, last, sockets } = setup();
        client.connect();
        last().establish();
        last().serverClose(1006);
        for (let i = 0; i < 4; i += 1) {
            vi.advanceTimersByTime(30_000);
            last().serverClose(1006);
        }
        const before = sockets.length;

        client.reconnect();
        expect(sockets).toHaveLength(before + 1);
    });

    it('leaves a channel and ignores its events afterwards', async () => {
        const { client, last } = setup();
        client.connect();
        last().establish();
        const channel = client.subscribe('private-users.7');
        await vi.waitFor(() => expect(last().events()).toContain('pusher:subscribe'));
        last().receive('pusher_internal:subscription_succeeded', {}, 'private-users.7');
        const received: unknown[] = [];
        channel.bind('MessageSent', (data) => received.push(data));

        client.unsubscribe('private-users.7');
        last().receive('MessageSent', {}, 'private-users.7');

        expect(last().sent.at(-1)).toEqual({ event: 'pusher:unsubscribe', data: { channel: 'private-users.7' } });
        expect(received).toEqual([]);
    });
});
