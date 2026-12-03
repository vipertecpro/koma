/**
 * Koma's own Pusher-protocol client: it speaks to Reverb, or to any Pusher-compatible service,
 * without Laravel Echo or pusher-js. It connects, subscribes to public, private and presence
 * channels (asking the app to sign each private one), reconnects with backoff and jitter, and
 * pings when the line goes quiet so a dead connection is noticed and replaced.
 *
 * The socket only ever carries signals ("conversation 12 has a new message"), never message
 * bodies; pages fetch the content over HTTPS. See docs/22-realtime.md.
 */

export type ConnectionState = 'idle' | 'connecting' | 'connected' | 'unavailable' | 'failed' | 'disconnected';

/** What the app's authorization endpoint returns for a private or presence channel. */
export interface ChannelAuth {
    auth: string;
    channel_data?: string;
}

export interface RealtimeConfig {
    key: string;
    host: string;
    port: number;
    scheme: 'http' | 'https';
    path?: string;
}

/** The parts of the browser's WebSocket the client uses, so tests can hand it a fake. */
export interface SocketLike {
    readonly readyState: number;
    onopen: ((event: unknown) => void) | null;
    onmessage: ((event: { data: unknown }) => void) | null;
    onclose: ((event: { code: number }) => void) | null;
    onerror: ((event: unknown) => void) | null;
    send(data: string): void;
    close(code?: number, reason?: string): void;
}

export interface RealtimeOptions extends RealtimeConfig {
    /** Signs a subscription: POSTs the socket ID and channel name to the app and returns its answer. */
    authorize: (socketId: string, channel: string) => Promise<ChannelAuth>;
    socket?: (url: string) => SocketLike;
    random?: () => number;
}

export interface Member {
    id: string;
    info: unknown;
}

type Handler = (data: unknown) => void;

const PONG_TIMEOUT = 30_000;
const MAX_ACTIVITY = 120_000;
const MAX_BACKOFF = 30_000;
/** How many times a channel's signature is asked for again after it fails, before giving up. */
const MAX_JOIN_ATTEMPTS = 6;
const OPEN = 1;

/** Pusher sends event data JSON-encoded inside the JSON frame; client events arrive as objects. */
function decode(data: unknown): unknown {
    if (typeof data !== 'string') {
        return data;
    }
    try {
        return JSON.parse(data);
    } catch {
        return data;
    }
}

export class Channel {
    subscribed = false;
    readonly members = new Map<string, unknown>();
    private readonly handlers = new Map<string, Set<Handler>>();

    constructor(
        readonly name: string,
        private readonly client: Realtime,
    ) {}

    get needsAuth(): boolean {
        return this.name.startsWith('private-') || this.name.startsWith('presence-');
    }

    get isPresence(): boolean {
        return this.name.startsWith('presence-');
    }

    /**
     * Listens for an event. Besides the app's own events, a channel emits `subscribed`,
     * `subscription_error`, and on presence channels `members`, `member_added` and `member_removed`.
     */
    bind(event: string, handler: Handler): () => void {
        const set = this.handlers.get(event) ?? new Set<Handler>();
        set.add(handler);
        this.handlers.set(event, set);

        return () => set.delete(handler);
    }

    /** Sends a client event to the channel's other subscribers, such as "typing". */
    whisper(event: string, data: Record<string, unknown> = {}): void {
        if (this.subscribed && this.needsAuth) {
            this.client.send({ event: `client-${event}`, channel: this.name, data });
        }
    }

    emit(event: string, data: unknown): void {
        this.handlers.get(event)?.forEach((handler) => handler(data));
    }

    handle(event: string, data: unknown, userId?: string): void {
        switch (event) {
            case 'pusher_internal:subscription_succeeded': {
                this.subscribed = true;
                this.members.clear();
                const presence = (data as { presence?: { hash?: Record<string, unknown> } } | null)?.presence;
                Object.entries(presence?.hash ?? {}).forEach(([id, info]) => this.members.set(id, info));
                this.emit('subscribed', data);
                if (this.isPresence) {
                    this.emit('members', this.memberList());
                }
                return;
            }
            case 'pusher:subscription_error':
                this.subscribed = false;
                this.emit('subscription_error', data);
                return;
            case 'pusher_internal:member_added': {
                const member = data as { user_id: string; user_info: unknown };
                this.members.set(String(member.user_id), member.user_info);
                this.emit('member_added', { id: String(member.user_id), info: member.user_info });
                this.emit('members', this.memberList());
                return;
            }
            case 'pusher_internal:member_removed': {
                const id = String((data as { user_id: string }).user_id);
                this.members.delete(id);
                this.emit('member_removed', { id });
                this.emit('members', this.memberList());
                return;
            }
        }

        // On presence channels Reverb stamps client events with the sender's ID, which a
        // browser can't forge, so listeners can trust `user_id` over anything in the payload.
        const payload =
            userId !== undefined && data !== null && typeof data === 'object' ? { ...data, user_id: userId } : data;
        this.emit(event, payload);
    }

    memberList(): Member[] {
        return [...this.members].map(([id, info]) => ({ id, info }));
    }
}

export class Realtime {
    state: ConnectionState = 'idle';
    socketId: string | null = null;
    private socket: SocketLike | null = null;
    private readonly channels = new Map<string, Channel>();
    private readonly stateHandlers = new Set<(state: ConnectionState) => void>();
    private attempts = 0;
    private activity = MAX_ACTIVITY;
    private activityTimer: ReturnType<typeof setTimeout> | undefined;
    private pongTimer: ReturnType<typeof setTimeout> | undefined;
    private retryTimer: ReturnType<typeof setTimeout> | undefined;

    constructor(private readonly options: RealtimeOptions) {}

    get url(): string {
        const { scheme, host, port, path = '', key } = this.options;
        const ws = scheme === 'https' ? 'wss' : 'ws';

        return `${ws}://${host}:${port}${path}/app/${encodeURIComponent(key)}?protocol=7&client=koma&version=1&flash=false`;
    }

    connect(): void {
        if (this.socket || this.state === 'failed') {
            return;
        }
        clearTimeout(this.retryTimer);
        this.setState('connecting');

        const open = this.options.socket ?? ((url: string) => new WebSocket(url) as unknown as SocketLike);
        const socket = open(this.url);
        this.socket = socket;
        socket.onmessage = (event) => this.receive(event.data);
        socket.onclose = (event) => this.closed(socket, event.code);
        socket.onerror = () => undefined;
    }

    /** Closes the connection and stops reconnecting, until `connect` is called again. */
    disconnect(): void {
        clearTimeout(this.retryTimer);
        this.stopHeartbeat();
        const socket = this.socket;
        this.socket = null;
        this.socketId = null;
        this.channels.forEach((channel) => (channel.subscribed = false));
        socket?.close(1000);
        if (this.state !== 'failed') {
            this.setState('disconnected');
        }
    }

    /** Joins a channel by its full name, such as `private-users.7`; joining twice returns the same one. */
    subscribe(name: string): Channel {
        let channel = this.channels.get(name);
        if (!channel) {
            channel = new Channel(name, this);
            this.channels.set(name, channel);
            if (this.state === 'connected') {
                void this.join(channel);
            }
        }

        return channel;
    }

    unsubscribe(name: string): void {
        const channel = this.channels.get(name);
        if (!channel) {
            return;
        }
        this.channels.delete(name);
        if (channel.subscribed) {
            this.send({ event: 'pusher:unsubscribe', data: { channel: name } });
        }
        channel.subscribed = false;
    }

    onState(handler: (state: ConnectionState) => void): () => void {
        this.stateHandlers.add(handler);

        return () => this.stateHandlers.delete(handler);
    }

    send(frame: Record<string, unknown>): void {
        if (this.socket?.readyState === OPEN) {
            this.socket.send(JSON.stringify(frame));
        }
    }

    private setState(state: ConnectionState): void {
        if (this.state !== state) {
            this.state = state;
            this.stateHandlers.forEach((handler) => handler(state));
        }
    }

    private async join(channel: Channel, attempt = 0): Promise<void> {
        const socketId = this.socketId;
        if (!socketId) {
            return;
        }
        let auth: ChannelAuth | null = null;
        if (channel.needsAuth) {
            try {
                auth = await this.options.authorize(socketId, channel.name);
            } catch (error) {
                channel.emit('subscription_error', error);
                // Signing usually fails for a passing reason (a network blip, an expired XSRF
                // cookie, a 429), so ask again with backoff while this connection and channel last.
                // Pages poll meanwhile, because the channel isn't subscribed.
                if (attempt + 1 < MAX_JOIN_ATTEMPTS) {
                    const delay = Math.min(MAX_BACKOFF, 1000 * 2 ** attempt);
                    setTimeout(() => {
                        if (this.socketId === socketId && this.channels.get(channel.name) === channel) {
                            void this.join(channel, attempt + 1);
                        }
                    }, delay);
                }
                return;
            }
        }
        // The connection may have been replaced, or the channel left, while the app answered.
        if (this.socketId !== socketId || this.channels.get(channel.name) !== channel) {
            return;
        }
        this.send({ event: 'pusher:subscribe', data: { channel: channel.name, ...auth } });
    }

    private receive(raw: unknown): void {
        this.heartbeat();
        let frame: { event?: string; channel?: string; data?: unknown; user_id?: string };
        try {
            frame = JSON.parse(String(raw));
        } catch {
            return;
        }
        const data = decode(frame.data);

        switch (frame.event) {
            case 'pusher:connection_established': {
                const established = data as { socket_id: string; activity_timeout?: number };
                this.socketId = established.socket_id;
                this.activity = Math.min((established.activity_timeout ?? 120) * 1000, MAX_ACTIVITY);
                this.attempts = 0;
                this.setState('connected');
                this.heartbeat();
                this.channels.forEach((channel) => void this.join(channel));
                return;
            }
            case 'pusher:ping':
                this.send({ event: 'pusher:pong', data: {} });
                return;
            case 'pusher:pong':
                return;
            case 'pusher:error': {
                const code = (data as { code?: number } | null)?.code ?? 0;
                // 4000-4099: the server won't take this connection (a wrong key, an origin it refuses).
                if (code >= 4000 && code < 4100) {
                    this.fail();
                }
                return;
            }
        }

        if (frame.channel) {
            this.channels.get(frame.channel)?.handle(frame.event ?? '', data, frame.user_id);
        }
    }

    private closed(socket: SocketLike, code: number): void {
        if (socket !== this.socket) {
            return;
        }
        this.socket = null;
        this.socketId = null;
        this.stopHeartbeat();
        this.channels.forEach((channel) => (channel.subscribed = false));
        if (code >= 4000 && code < 4100) {
            this.fail();
            return;
        }
        this.setState('unavailable');
        // 4200-4299 ask for an immediate reconnect; anything else backs off, with jitter so a
        // restarted server isn't hit by every client in the same second.
        const base = Math.min(MAX_BACKOFF, 1000 * 2 ** this.attempts);
        const random = this.options.random ?? Math.random;
        const delay = code >= 4200 && code < 4300 ? 0 : base / 2 + (base / 2) * random();
        this.attempts += 1;
        this.retryTimer = setTimeout(() => this.connect(), delay);
    }

    /**
     * Gives up on a socket without waiting for its close handshake, which never completes when the
     * network has gone, and reconnects as if the server had closed it with `code`.
     */
    private drop(code: number): void {
        const socket = this.socket;
        if (!socket) {
            return;
        }
        socket.onclose = null;
        socket.close(code);
        this.closed(socket, code);
    }

    /**
     * Reconnects now rather than at the end of the backoff, such as when an app comes back to the
     * front. A connection already being opened is left to finish, so coming back to the tab during
     * a slow handshake doesn't start it again.
     */
    reconnect(): void {
        if (this.state !== 'unavailable' || this.socket) {
            return;
        }
        this.attempts = 0;
        this.connect();
    }

    private fail(): void {
        this.disconnect();
        this.setState('failed');
    }

    /** Any frame proves the line is alive; after a quiet spell we ping, and close if nothing answers. */
    private heartbeat(): void {
        this.stopHeartbeat();
        if (!this.socketId) {
            return;
        }
        this.activityTimer = setTimeout(() => {
            this.send({ event: 'pusher:ping', data: {} });
            this.pongTimer = setTimeout(() => this.drop(4201), PONG_TIMEOUT);
        }, this.activity);
    }

    private stopHeartbeat(): void {
        clearTimeout(this.activityTimer);
        clearTimeout(this.pongTimer);
    }
}
