import { Head, Link, router, usePage } from '@inertiajs/react';
import { Avatar, Button, ChatThread, Icon, buttonClass, useChannel, useConnectionState, useResume } from '@koma/ui';
import type { ChatMessage, ChatSeen } from '@koma/ui';
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { FormEvent, KeyboardEvent } from 'react';

import VerifiedBadge from '@/components/VerifiedBadge';
import AppLayout from '@/layouts/AppLayout';
import { UNREAD_CHANGED, quietly, send, timerLabel, tooFast } from '@/messages';
import type { SharedProps } from '@/types';
import type { ConversationView, MessageLimits } from '@/types/messages';

type Load = 'newest' | 'older' | 'newer';

/**
 * One conversation. The page holds the messages it has loaded and adds to them: older pages above,
 * newer ones below. Newer ones arrive by cursor ("everything after the last one I have") when a
 * signal says so, when the live connection comes back, when the tab comes back, and every ten
 * seconds while there's no live connection at all.
 */
export default function Show({ conversation, limits }: { conversation: ConversationView; limits: MessageLimits }) {
    const me = usePage<SharedProps>().props.auth.user;
    const id = conversation.id;
    const [messages, setMessages] = useState<ChatMessage[]>(conversation.messages);
    const [next, setNext] = useState<number | null>(conversation.next);
    const [seen, setSeen] = useState<ChatSeen[]>(conversation.seen);
    const [typing, setTyping] = useState<Record<number, number>>({});
    const [loadingOlder, setLoadingOlder] = useState(false);
    const load = useRef<Load>('newest');
    const anchor = useRef<number | null>(null);
    const end = useRef<HTMLDivElement>(null);
    const state = useConnectionState();
    const newest = messages.length > 0 ? messages[messages.length - 1].id : 0;
    const newestRef = useRef(newest);
    newestRef.current = newest;
    const heldRef = useRef(messages);
    heldRef.current = messages;

    // Fold each answer from the server into what the page already holds.
    useEffect(() => {
        const kind = load.current;
        load.current = 'newest';
        setSeen(conversation.seen);
        if (kind === 'newer' && conversation.more) {
            // Too much was missed to catch up in one answer: start again from the newest page.
            router.reload({ only: ['conversation'] });
            return;
        }
        const held = heldRef.current;
        const incoming = conversation.messages;
        const heldNewest = held.length > 0 ? held[held.length - 1].id : 0;
        const gap =
            kind === 'newest' && conversation.next !== null && incoming.length > 0 && incoming[0].id > heldNewest;
        if (held.length === 0 || gap) {
            setMessages(incoming);
            setNext(conversation.next);
            return;
        }
        if (kind === 'older') setNext(conversation.next);
        const byId = new Map(held.map((message) => [message.id, message]));
        incoming.forEach((message) => byId.set(message.id, message));
        setMessages([...byId.values()].sort((a, b) => a.id - b.id));
    }, [conversation]);

    const catchUp = useCallback(() => {
        load.current = 'newer';
        router.reload({ only: ['conversation'], data: { after: newestRef.current }, preserveUrl: true, ...quietly });
    }, []);

    useChannel(me ? `private-users.${me.id}` : null, {
        'message.sent': (data) => {
            if ((data as { conversation_id: number }).conversation_id === id) catchUp();
        },
        'conversation.seen': (data) => {
            const signal = data as { conversation_id: number; user_id: number; message_id: number };
            if (signal.conversation_id !== id) return;
            setSeen((held) => [
                ...held.filter((entry) => entry.user_id !== signal.user_id),
                { user_id: signal.user_id, message_id: signal.message_id },
            ]);
        },
        'conversation.typing': (data) => {
            const signal = data as { conversation_id: number; user_id: number };
            if (signal.conversation_id !== id || signal.user_id === me?.id) return;
            setTyping((held) => ({ ...held, [signal.user_id]: Date.now() }));
        },
        'conversation.updated': (data) => {
            if ((data as { conversation_id: number }).conversation_id === id) router.reload({ only: ['conversation'] });
        },
        'conversation.removed': (data) => {
            if ((data as { conversation_id: number }).conversation_id === id) router.visit('/messages');
        },
    });
    useResume(catchUp);

    // Back from no connection: fetch what was missed. No connection at all: ask every ten seconds.
    const wasConnected = useRef(state === 'connected');
    useEffect(() => {
        if (state === 'connected' && !wasConnected.current) catchUp();
        wasConnected.current = state === 'connected';
        if (state === 'connected') return undefined;
        const timer = window.setInterval(catchUp, 10_000);

        return () => window.clearInterval(timer);
    }, [state, catchUp]);

    // "Typing" lasts six seconds after the last signal.
    useEffect(() => {
        if (Object.keys(typing).length === 0) return undefined;
        const timer = window.setTimeout(() => {
            const now = Date.now();
            setTyping((held) => Object.fromEntries(Object.entries(held).filter(([, at]) => now - at < 6000)));
        }, 1000);

        return () => window.clearTimeout(timer);
    }, [typing]);

    // Mark what's on screen as read while the tab is visible. Requests can be read too: the sender
    // isn't told until the request is accepted.
    const readUpTo = useRef(conversation.read_message_id);
    useEffect(() => {
        const mark = () => {
            if (document.visibilityState !== 'visible' || newest <= readUpTo.current) return;
            readUpTo.current = newest;
            void send('POST', `/messages/${id}/read`, { message_id: newest })
                .then(() => window.dispatchEvent(new Event(UNREAD_CHANGED)))
                .catch(() => {
                    readUpTo.current = 0;
                });
        };
        mark();
        document.addEventListener('visibilitychange', mark);

        return () => document.removeEventListener('visibilitychange', mark);
    }, [newest, id]);

    // Stay at the foot as messages arrive; keep the reader's place when older ones load above.
    useLayoutEffect(() => {
        if (anchor.current !== null) {
            window.scrollBy(0, document.documentElement.scrollHeight - anchor.current);
            anchor.current = null;
            return;
        }
        const nearFoot = window.innerHeight + window.scrollY >= document.documentElement.scrollHeight - 320;
        if (nearFoot || messages.length <= 30) end.current?.scrollIntoView({ block: 'end' });
    }, [messages]);

    const older = () => {
        if (!next) return;
        load.current = 'older';
        anchor.current = document.documentElement.scrollHeight;
        router.reload({
            only: ['conversation'],
            data: { before: next },
            preserveUrl: true,
            onStart: () => setLoadingOlder(true),
            onFinish: () => setLoadingOlder(false),
        });
    };

    const now = Date.now();
    const shown = messages.filter((message) => !message.expires_at || Date.parse(message.expires_at) > now);
    const people = conversation.people.map(({ id: personId, name, handle, avatar_url }) => ({
        id: personId,
        name,
        handle,
        avatar_url,
    }));
    const typingNames = Object.keys(typing)
        .map((userId) => conversation.people.find((person) => person.id === Number(userId))?.name)
        .filter((name): name is string => Boolean(name));
    const other = conversation.members.find((member) => !member.is_me)?.person;
    const group = conversation.kind === 'group';
    const request = conversation.status === 'request';

    return (
        <AppLayout>
            <Head title={conversation.title} />
            <div className="k-page grid max-w-[720px] pt-4">
                <header className="sticky top-[calc(var(--k-header)+env(safe-area-inset-top))] z-10 -mx-1 flex items-center gap-3 border-b border-line bg-bg px-1 py-3">
                    <Link href="/messages" className={buttonClass('ghost', 'k-button--icon')} aria-label="All messages">
                        <Icon name="chevronLeft" />
                    </Link>
                    <Avatar src={other?.avatar_url} name={other?.name ?? conversation.title} size={36} />
                    <div className="min-w-0 flex-1">
                        <h1 className="m-0 flex items-center gap-1 truncate text-base font-semibold">
                            <span className="truncate" dir="auto">
                                {conversation.title}
                            </span>
                            {!group && other?.verified ? <VerifiedBadge size={13} /> : null}
                        </h1>
                        <p className="m-0 truncate text-xs text-subtle">
                            {group ? (
                                `${conversation.members_count} members`
                            ) : other ? (
                                <Link href={`/@${other.handle}`} className="text-subtle no-underline hover:text-fg">
                                    @{other.handle}
                                </Link>
                            ) : null}
                            {conversation.disappear_after ? (
                                <>
                                    {' · '}
                                    <Icon name="clock" size={11} className="inline align-[-1px]" /> Disappear after{' '}
                                    {timerLabel(conversation.disappear_after)}
                                </>
                            ) : null}
                        </p>
                    </div>
                    <Link
                        href={`/messages/${id}/settings`}
                        className={buttonClass('ghost', 'k-button--icon')}
                        aria-label="Conversation settings"
                    >
                        <Icon name="settings" />
                    </Link>
                </header>

                {next ? (
                    <Button className="mt-4 justify-self-center" size="sm" disabled={loadingOlder} onClick={older}>
                        {loadingOlder ? 'Loading…' : 'Older messages'}
                    </Button>
                ) : shown.length > 0 ? (
                    <p className="mt-4 mb-0 text-center text-xs text-subtle">
                        {group ? 'The start of this group' : 'The start of your conversation'}
                    </p>
                ) : null}

                {shown.length === 0 ? (
                    <p className="my-16 text-center text-sm text-muted">
                        {conversation.disappear_after
                            ? `Messages here disappear after ${timerLabel(conversation.disappear_after)}.`
                            : 'No messages yet. Say hello.'}
                    </p>
                ) : null}

                <ChatThread messages={shown} people={people} seen={seen} group={group} typing={typingNames} />
                {/* track B: report a message goes here */}
                {/* Scrolled to with room for the composer (and the tab bar on phones) below it. */}
                <div ref={end} className="scroll-mb-[calc(150px+env(safe-area-inset-bottom))] md:scroll-mb-24" />

                {request ? (
                    <div className="k-request" role="region" aria-label="Message request">
                        <p className="m-0 text-sm">
                            <strong>{conversation.title}</strong>{' '}
                            {group
                                ? 'added you to this group. Join to reply and see when others are here.'
                                : "wants to message you. They won't see that you've read this until you accept."}
                        </p>
                        <div className="flex flex-wrap gap-2">
                            <Button
                                variant="primary"
                                size="sm"
                                onClick={() => router.post(`/messages/${id}/acceptance`, {}, { preserveScroll: true })}
                            >
                                {group ? 'Join' : 'Accept'}
                            </Button>
                            <Button size="sm" onClick={() => router.delete(`/messages/${id}/acceptance`)}>
                                Decline
                            </Button>
                        </div>
                        <p className="m-0 text-xs text-subtle">
                            Declining is quiet: they aren't told. Replying accepts the request.
                        </p>
                    </div>
                ) : null}

                <Composer id={id} limits={limits} block={conversation.send_block} />
            </div>
        </AppLayout>
    );
}

/** Enter sends, Shift+Enter starts a new line. "Typing" goes out at most every four seconds. */
function Composer({ id, limits, block }: { id: number; limits: MessageLimits; block: string | null }) {
    const [body, setBody] = useState('');
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState<string | null>(null);
    const lastTyping = useRef(0);
    const length = Array.from(body).length; // Code points, as the server counts them.
    const over = length > limits.body;

    const submit = (event?: FormEvent) => {
        event?.preventDefault();
        if (busy || body.trim() === '' || over) return;
        router.post(
            `/messages/${id}/messages`,
            { body },
            {
                preserveScroll: true,
                onStart: () => setBusy(true),
                onFinish: () => setBusy(false),
                onSuccess: () => {
                    setBody('');
                    setError(null);
                },
                onError: (bag) => setError((bag as Record<string, string>).body ?? 'That message could not be sent.'),
                onHttpException: tooFast(setError),
            },
        );
    };

    const keyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
        if (event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) {
            event.preventDefault();
            submit();
        }
    };

    const typed = (value: string) => {
        setBody(value);
        if (value.trim() !== '' && Date.now() - lastTyping.current > 4000) {
            lastTyping.current = Date.now();
            void send('POST', `/messages/${id}/typing`).catch(() => undefined);
        }
    };

    if (block) {
        return (
            <p className="k-chat-composer m-0 block text-center text-sm text-muted" role="status">
                {block}
            </p>
        );
    }

    return (
        <form className="k-chat-composer" onSubmit={submit}>
            {/* media track: pictures in messages go here */}
            <div className="grid gap-1">
                <label htmlFor="message-body" className="sr-only">
                    Message
                </label>
                <textarea
                    id="message-body"
                    className="k-textarea"
                    rows={1}
                    dir="auto"
                    value={body}
                    placeholder="Message"
                    onChange={(event) => typed(event.target.value)}
                    onKeyDown={keyDown}
                    aria-invalid={error || over ? true : undefined}
                    aria-describedby={error || length > limits.body - 200 ? 'message-note' : undefined}
                />
                {error || length > limits.body - 200 ? (
                    <p id="message-note" className={`m-0 text-xs ${error || over ? 'text-danger' : 'text-subtle'}`}>
                        {error ?? `${length} / ${limits.body}`}
                    </p>
                ) : null}
            </div>
            <Button type="submit" variant="primary" disabled={busy || body.trim() === '' || over}>
                Send
            </Button>
        </form>
    );
}
