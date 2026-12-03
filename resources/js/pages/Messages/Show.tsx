import { Head, Link, router, usePage } from '@inertiajs/react';
import {
    Avatar,
    Button,
    ChatThread,
    Icon,
    ReportSheet,
    buttonClass,
    useChannel,
    useResume,
    useSubscribed,
} from '@koma/ui';
import type { ChatMessage, ChatSeen } from '@koma/ui';
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { FormEvent, KeyboardEvent } from 'react';

import { sendReport } from '@/components/Report';
import VerifiedBadge from '@/components/VerifiedBadge';
import AppLayout from '@/layouts/AppLayout';
import { UNREAD_CHANGED, inView, newClientId, send, timerLabel, tooFast } from '@/messages';
import type { SharedProps } from '@/types';
import type { ConversationView, MessageLimits } from '@/types/messages';

/** For refreshes nobody asked for. Removed from the conversation meanwhile: back to the inbox. */
const background = {
    onHttpException: (response: { status: number }) => {
        if (response.status === 404) router.visit('/messages');
        return false;
    },
    onNetworkError: () => false,
} as const;

/**
 * One conversation. The page holds the messages it has loaded and adds to them: older pages above,
 * newer ones below. Newer ones arrive by cursor ("everything after the last one I have") when a
 * signal says so, when signals start arriving again, when the tab comes back, and every ten
 * seconds while no signals can arrive at all.
 */
export default function Show({ conversation, limits }: { conversation: ConversationView; limits: MessageLimits }) {
    const me = usePage<SharedProps>().props.auth.user;
    const id = conversation.id;
    const [messages, setMessages] = useState<ChatMessage[]>(conversation.messages);
    const [next, setNext] = useState<number | null>(conversation.next);
    const [seen, setSeen] = useState<ChatSeen[]>(conversation.seen);
    const [typing, setTyping] = useState<Record<number, number>>({});
    const [loadingOlder, setLoadingOlder] = useState(false);
    const [atFoot, setAtFoot] = useState(true);
    const [notice, setNotice] = useState<string | null>(null);
    const [reporting, setReporting] = useState<number | null>(null);
    const [, setTick] = useState(0);
    const anchor = useRef<number | null>(null);
    const end = useRef<HTMLDivElement>(null);
    const newest = messages.length > 0 ? messages[messages.length - 1].id : 0;
    const newestRef = useRef(newest);
    newestRef.current = newest;
    const heldRef = useRef(messages);
    heldRef.current = messages;
    const heldId = useRef(id);

    // Fold each answer from the server into what the page already holds. The answer says which
    // window it carries, so two requests in flight at once can't be mistaken for each other.
    useEffect(() => {
        setSeen(conversation.seen);
        if (conversation.window === 'after' && conversation.more) {
            // Too much was missed to catch up in one answer: start again from the newest page.
            router.reload({ only: ['conversation'], ...background });
            return;
        }
        const held = heldId.current === conversation.id ? heldRef.current : [];
        heldId.current = conversation.id;
        const incoming = conversation.messages;
        const heldNewest = held.length > 0 ? held[held.length - 1].id : 0;
        const gap =
            conversation.window === 'newest' &&
            conversation.next !== null &&
            incoming.length > 0 &&
            incoming[0].id > heldNewest;
        if (held.length === 0 || gap) {
            setMessages(incoming);
            setNext(conversation.next);
            return;
        }
        if (conversation.window === 'before') setNext(conversation.next);
        const byId = new Map(held.map((message) => [message.id, message]));
        incoming.forEach((message) => byId.set(message.id, message));
        setMessages([...byId.values()].sort((a, b) => a.id - b.id));
    }, [conversation]);

    const catchUp = useCallback(() => {
        router.reload({ only: ['conversation'], data: { after: newestRef.current }, preserveUrl: true, ...background });
    }, []);

    const channel = useChannel(me ? `private-users.${me.id}` : null, {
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
            if ((data as { conversation_id: number }).conversation_id === id) {
                router.reload({ only: ['conversation'], ...background });
            }
        },
        'conversation.removed': (data) => {
            if ((data as { conversation_id: number }).conversation_id === id) router.visit('/messages');
        },
    });
    const live = useSubscribed(channel);
    useResume(catchUp);

    // Signals arriving again (or for the first time since the page loaded): fetch what came in
    // between. No signals: ask every ten seconds while the tab is in view.
    const wasLive = useRef(live);
    useEffect(() => {
        if (live && !wasLive.current) catchUp();
        wasLive.current = live;
        if (live) return undefined;
        const timer = window.setInterval(() => inView() && catchUp(), 10_000);

        return () => window.clearInterval(timer);
    }, [live, catchUp]);

    // "Typing" lasts six seconds after the last signal.
    useEffect(() => {
        if (Object.keys(typing).length === 0) return undefined;
        const timer = window.setTimeout(() => {
            const now = Date.now();
            setTyping((held) => Object.fromEntries(Object.entries(held).filter(([, at]) => now - at < 6000)));
        }, 1000);

        return () => window.clearTimeout(timer);
    }, [typing]);

    // Whether the foot of the conversation is on screen: only then has the newest message been seen.
    useEffect(() => {
        const node = end.current;
        if (!node || typeof IntersectionObserver === 'undefined') return undefined;
        const observer = new IntersectionObserver(([entry]) => setAtFoot(entry.isIntersecting), {
            rootMargin: '0px 0px 240px 0px',
        });
        observer.observe(node);

        return () => observer.disconnect();
    }, []);

    // Mark the newest message read while the tab is visible and the reader is at the foot. The
    // first look always says so, which also clears a count the page can't show (a message from
    // someone since banned). Requests can be read too: the sender isn't told until it's accepted.
    const readUpTo = useRef(0);
    const [retry, setRetry] = useState(0);
    useEffect(() => {
        const mark = () => {
            if (!inView() || !atFoot || newest <= readUpTo.current) return;
            const before = readUpTo.current;
            readUpTo.current = newest;
            void send('POST', `/messages/${id}/read`, { message_id: newest })
                .then((response) => {
                    if (!response.ok) throw new Error(`Not marked read (${response.status}).`);
                    window.dispatchEvent(new Event(UNREAD_CHANGED));
                })
                .catch(() => {
                    // Offline, or asked to slow down: try again shortly.
                    readUpTo.current = before;
                    window.setTimeout(() => setRetry((count) => count + 1), 5000);
                });
        };
        mark();
        document.addEventListener('visibilitychange', mark);

        return () => document.removeEventListener('visibilitychange', mark);
    }, [newest, id, atFoot, retry]);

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
        anchor.current = document.documentElement.scrollHeight;
        router.reload({
            only: ['conversation'],
            data: { before: next },
            preserveUrl: true,
            onStart: () => setLoadingOlder(true),
            onFinish: () => setLoadingOlder(false),
        });
    };

    // A message due to disappear goes when its time comes, not whenever something else redraws.
    const soonest = Math.min(
        ...messages.map((message) => (message.expires_at ? Date.parse(message.expires_at) : Infinity)),
    );
    useEffect(() => {
        if (!Number.isFinite(soonest)) return undefined;
        const timer = window.setTimeout(() => setTick((count) => count + 1), Math.max(0, soonest - Date.now()) + 50);

        return () => window.clearTimeout(timer);
    }, [soonest]);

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

                <ChatThread
                    messages={shown}
                    people={people}
                    seen={seen}
                    group={group}
                    typing={typingNames}
                    onReport={(message) => setReporting(message.id)}
                />
                <ReportSheet
                    open={reporting !== null}
                    onClose={() => setReporting(null)}
                    target={{ type: 'message', id: reporting ?? 0, label: 'this message' }}
                    send={sendReport}
                />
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
                                onClick={() =>
                                    router.post(
                                        `/messages/${id}/acceptance`,
                                        {},
                                        { preserveScroll: true, onHttpException: tooFast(setNotice) },
                                    )
                                }
                            >
                                {group ? 'Join' : 'Accept'}
                            </Button>
                            <Button
                                size="sm"
                                onClick={() =>
                                    router.delete(`/messages/${id}/acceptance`, { onHttpException: tooFast(setNotice) })
                                }
                            >
                                Decline
                            </Button>
                        </div>
                        {notice ? (
                            <p className="m-0 text-xs text-danger" role="alert">
                                {notice}
                            </p>
                        ) : null}
                        <p className="m-0 text-xs text-subtle">
                            Declining is quiet: they aren't told. Replying accepts the request.
                        </p>
                    </div>
                ) : null}

                <Composer
                    id={id}
                    limits={limits}
                    block={conversation.closed ? 'This conversation is closed.' : conversation.send_block}
                />
            </div>
        </AppLayout>
    );
}

/**
 * With a keyboard and mouse, Enter sends and Shift+Enter starts a new line. On a touch screen Enter
 * is the only way to start a new line, so there it does that and the Send button sends. "Typing"
 * goes out at most every four seconds.
 */
function Composer({ id, limits, block }: { id: number; limits: MessageLimits; block: string | null }) {
    const [body, setBody] = useState('');
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState<string | null>(null);
    const lastTyping = useRef(0);
    // The same id goes with every try of the same text, so a retry after a lost answer is stored once.
    const clientId = useRef(newClientId());
    const [enterSends] = useState(() => typeof window !== 'undefined' && window.matchMedia('(pointer: fine)').matches);
    const length = Array.from(body).length; // Code points, as the server counts them.
    const over = length > limits.body;

    const submit = (event?: FormEvent) => {
        event?.preventDefault();
        if (busy || body.trim() === '' || over) return;
        router.post(
            `/messages/${id}/messages`,
            { body, client_id: clientId.current },
            {
                preserveScroll: true,
                onStart: () => setBusy(true),
                onFinish: () => setBusy(false),
                onSuccess: () => {
                    setBody('');
                    setError(null);
                    clientId.current = newClientId();
                },
                onError: (bag) => setError((bag as Record<string, string>).body ?? 'That message could not be sent.'),
                onHttpException: tooFast(setError),
            },
        );
    };

    const keyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
        if (enterSends && event.key === 'Enter' && !event.shiftKey && !event.nativeEvent.isComposing) {
            event.preventDefault();
            submit();
        }
    };

    const typed = (value: string) => {
        setBody(value);
        clientId.current = newClientId();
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
                    enterKeyHint={enterSends ? 'send' : 'enter'}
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
