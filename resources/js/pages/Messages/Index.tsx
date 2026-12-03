import { Head, Link, router, usePage } from '@inertiajs/react';
import { Avatar, Button, EmptyState, Icon, buttonClass, useChannel, useResume, useSubscribed } from '@koma/ui';
import { useCallback, useEffect, useRef, useState } from 'react';

import { timeAgo } from '@/components/Post';
import VerifiedBadge from '@/components/VerifiedBadge';
import AppLayout from '@/layouts/AppLayout';
import { inView, quietly } from '@/messages';
import type { SharedProps } from '@/types';
import type { ConversationCard, ConversationList } from '@/types/messages';

const SIGNALS = [
    'message.sent',
    'conversation.added',
    'conversation.updated',
    'conversation.removed',
    'conversation.read',
];

/**
 * The inbox, or the requests folder: conversations with the newest activity first. Signals and the
 * tab coming back reload the first page, which goes on top of any older pages already loaded;
 * while no signals can arrive it reloads every 20 seconds the tab is in view.
 */
export default function Index({ list }: { list: ConversationList }) {
    const me = usePage<SharedProps>().props.auth.user;
    const requests = list.folder === 'requests';
    const [rows, setRows] = useState<ConversationCard[]>(list.conversations);
    const [next, setNext] = useState<number | null>(list.next);
    const [loading, setLoading] = useState(false);
    // Whether older pages have been added below the first, and for which folder.
    const extended = useRef(false);
    const folder = useRef(list.folder);

    // The answer says whether it continues the list. A page of older conversations goes below; a
    // fresh first page goes on top, keeping older pages already loaded so a signal doesn't throw
    // away what the fan scrolled to.
    useEffect(() => {
        if (folder.current !== list.folder) {
            folder.current = list.folder;
            extended.current = false;
        }
        if (list.continues) {
            extended.current = true;
            setRows((shown) => [
                ...shown,
                ...list.conversations.filter((row) => !shown.some((had) => had.id === row.id)),
            ]);
            setNext(list.next);
            return;
        }
        if (!extended.current) {
            setRows(list.conversations);
            setNext(list.next);
            return;
        }
        const fresh = new Set(list.conversations.map((row) => row.id));
        setRows((shown) => [...list.conversations, ...shown.filter((row) => !fresh.has(row.id))]);
    }, [list]);

    const refresh = useCallback(() => router.reload({ only: ['list'], ...quietly }), []);
    const channel = useChannel(
        me ? `private-users.${me.id}` : null,
        Object.fromEntries(SIGNALS.map((name) => [name, refresh])),
    );
    const live = useSubscribed(channel);
    useResume(refresh);
    const wasLive = useRef(live);
    useEffect(() => {
        if (live && !wasLive.current) refresh();
        wasLive.current = live;
        if (live) return undefined;
        const timer = window.setInterval(() => inView() && refresh(), 20_000);

        return () => window.clearInterval(timer);
    }, [live, refresh]);

    const older = () => {
        if (!next) return;
        router.reload({
            only: ['list'],
            data: { before: next },
            preserveUrl: true,
            onStart: () => setLoading(true),
            onFinish: () => setLoading(false),
        });
    };

    return (
        <AppLayout>
            <Head title={requests ? 'Message requests' : 'Messages'} />
            <div className="k-page grid max-w-[720px] gap-5 pt-8">
                <div className="flex flex-wrap items-center justify-between gap-3">
                    <h1 className="m-0 text-2xl font-semibold tracking-[-0.02em]">Messages</h1>
                    <div className="flex gap-2">
                        <Link href="/messages/new?group=1" className={buttonClass('secondary', '', 'sm')}>
                            <Icon name="users" size={15} />
                            New group
                        </Link>
                        <Link href="/messages/new" className={buttonClass('primary', '', 'sm')}>
                            <Icon name="edit" size={15} />
                            New message
                        </Link>
                    </div>
                </div>

                <nav className="k-tabs" aria-label="Folders">
                    <Link href="/messages" className="k-tab" aria-current={requests ? undefined : 'page'}>
                        Inbox
                        {list.unread.inbox > 0 ? <span className="k-unread ml-1.5">{list.unread.inbox}</span> : null}
                    </Link>
                    <Link
                        href="/messages?folder=requests"
                        className="k-tab"
                        aria-current={requests ? 'page' : undefined}
                    >
                        Requests
                        {list.unread.requests > 0 ? (
                            <span className="k-unread ml-1.5">{list.unread.requests}</span>
                        ) : null}
                    </Link>
                </nav>

                {requests ? (
                    <p className="m-0 text-sm text-muted">
                        Messages from people you don't follow wait here. They won't know you've read them until you
                        accept, and declining doesn't tell them.
                    </p>
                ) : null}

                {rows.length === 0 ? (
                    requests ? (
                        <EmptyState title="No requests">
                            When someone you don't follow writes to you, it waits here for your answer.
                        </EmptyState>
                    ) : (
                        <EmptyState
                            title="No messages yet"
                            action={
                                <Link href="/messages/new" className={buttonClass('primary', '', 'sm')}>
                                    Message someone
                                </Link>
                            }
                        >
                            Write to a fan you follow, or start a group for a watch party.
                        </EmptyState>
                    )
                ) : (
                    <ul className="k-inbox" aria-label={requests ? 'Requests' : 'Conversations'}>
                        {rows.map((row) => (
                            <li key={row.id}>
                                <Row row={row} />
                            </li>
                        ))}
                    </ul>
                )}

                {next ? (
                    <Button className="justify-self-center" disabled={loading} onClick={older}>
                        {loading ? 'Loading…' : 'Older conversations'}
                    </Button>
                ) : rows.length > 0 ? (
                    <p className="m-0 text-center text-xs text-subtle">That's everything.</p>
                ) : null}

                <Receipts on={list.read_receipts} />
            </div>
        </AppLayout>
    );
}

function Row({ row }: { row: ConversationCard }) {
    const unread = row.unread > 0;
    const first = row.people[0];
    const second = row.people[1];
    const preview = row.last
        ? row.last.author && (row.kind === 'group' || row.last.by_me)
            ? `${row.last.author}: ${row.last.text}`
            : row.last.text
        : 'No messages yet';

    return (
        <Link href={`/messages/${row.id}`} className="k-inbox__row" data-unread={unread || undefined}>
            {row.kind === 'group' && second ? (
                <span className="k-faces" aria-hidden="true">
                    <Avatar src={first?.avatar_url} name={first?.name ?? '?'} size={32} />
                    <Avatar src={second.avatar_url} name={second.name} size={32} />
                </span>
            ) : (
                <Avatar src={first?.avatar_url} name={first?.name ?? row.title} size={44} />
            )}
            <span className="grid min-w-0 gap-0.5">
                <span className="k-inbox__title flex items-center gap-1">
                    <span className="truncate" dir="auto">
                        {row.title}
                    </span>
                    {row.kind === 'direct' && first?.verified ? <VerifiedBadge size={13} /> : null}
                    {row.kind === 'group' ? (
                        <span className="shrink-0 text-xs font-normal text-subtle">· {row.members_count}</span>
                    ) : null}
                </span>
                <span className="k-inbox__preview" dir="auto">
                    {preview}
                </span>
            </span>
            <span className="k-inbox__meta">
                {row.last ? <time dateTime={row.last.at}>{timeAgo(row.last.at)}</time> : <span />}
                {unread ? (
                    <span className="k-unread">
                        <span className="sr-only">Unread: </span>
                        {row.unread}
                    </span>
                ) : row.disappear_after ? (
                    <span title="Disappearing messages on">
                        <Icon name="clock" size={14} />
                        <span className="sr-only">Disappearing messages on</span>
                    </span>
                ) : null}
            </span>
        </Link>
    );
}

/** Read receipts are one switch for all of a fan's conversations, and they're mutual. */
export function Receipts({ on }: { on: boolean }) {
    return (
        <p className="m-0 flex flex-wrap items-center justify-center gap-x-2 gap-y-1 text-center text-xs text-subtle">
            <span>
                Read receipts are {on ? 'on' : 'off'}.{' '}
                {on
                    ? 'People see when you have read their messages.'
                    : "Nobody sees when you've read theirs, and you don't see when they've read yours."}
            </span>
            <button
                type="button"
                className="k-link cursor-pointer border-0 bg-transparent p-0 text-xs"
                onClick={() => router.put('/messages/receipts', { on: !on }, { preserveScroll: true })}
            >
                Turn {on ? 'off' : 'on'}
            </button>
        </p>
    );
}
