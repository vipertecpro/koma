import { Link, usePage } from '@inertiajs/react';
import { Icon, buttonClass, useChannel, useResume, useSubscribed } from '@koma/ui';
import { useCallback, useEffect, useState } from 'react';

import { UNREAD_CHANGED, inView, pulse } from '@/messages';
import type { SharedProps } from '@/types';
import type { Unread } from '@/types/messages';

const SIGNALS = ['message.sent', 'conversation.added', 'conversation.updated', 'conversation.removed'];

/**
 * Track D: the header's way to messages, with what's unread. Every page load brings the numbers;
 * between loads, a signal or the tab coming back asks the pulse again. While no signals can
 * arrive the badge asks every 30 seconds the tab is in view, so it's never wrong for long.
 */
export default function MessagesLink() {
    const { auth, messages_unread } = usePage<SharedProps>().props;
    const url = usePage().url;
    const me = auth.user;
    const [unread, setUnread] = useState<Unread | null>(messages_unread ?? null);

    useEffect(() => setUnread(messages_unread ?? null), [messages_unread]);

    const refresh = useCallback(() => {
        void pulse().then((answer) => answer && setUnread(answer.unread));
    }, []);

    const channel = useChannel(me ? `private-users.${me.id}` : null, {
        ...Object.fromEntries(SIGNALS.map((name) => [name, refresh])),
        'conversation.read': (data) => {
            const totals = (data as { unread?: Unread }).unread;
            if (totals) setUnread(totals);
        },
    });
    const live = useSubscribed(channel);
    useResume(refresh);
    useEffect(() => {
        window.addEventListener(UNREAD_CHANGED, refresh);

        return () => window.removeEventListener(UNREAD_CHANGED, refresh);
    }, [refresh]);

    useEffect(() => {
        if (live) return undefined;
        const timer = window.setInterval(() => inView() && refresh(), 30_000);

        return () => window.clearInterval(timer);
    }, [live, refresh]);

    const total = (unread?.inbox ?? 0) + (unread?.requests ?? 0);
    const current = url === '/messages' || url.startsWith('/messages/') || url.startsWith('/messages?');

    return (
        <Link
            href="/messages"
            className={buttonClass('ghost', 'k-button--icon relative')}
            aria-current={current ? 'page' : undefined}
            aria-label={total > 0 ? `Messages, ${total} unread` : 'Messages'}
        >
            <Icon name="message" />
            {total > 0 ? (
                <span className="k-unread absolute -top-0.5 -right-0.5 scale-90" aria-hidden="true">
                    {total > 99 ? '99+' : total}
                </span>
            ) : null}
        </Link>
    );
}
