import { Link, usePage } from '@inertiajs/react';
import { Avatar, Icon, buttonClass, useChannel, useResume } from '@koma/ui';
import type { IconName } from '@koma/ui';
import { useCallback, useEffect, useState } from 'react';

import { timeAgo } from '@/components/Post';
import { send } from '@/lib/send';
import { send as fetchJson } from '@/messages';
import type { AppNotification, NotificationKind, SharedProps } from '@/types';

/**
 * The header's bell, with the unread count from the shared props. Between page loads a
 * `notifications.changed` signal on the fan's own channel, or the tab coming back, asks the count
 * again; without realtime the count simply waits for the next page.
 */
export function NotificationBell({ current }: { current?: 'page' }) {
    const { auth, unread } = usePage<SharedProps>().props;
    const me = auth.user;
    const [count, setCount] = useState(unread ?? 0);

    useEffect(() => setCount(unread ?? 0), [unread]);

    const signedIn = me !== null;
    const refresh = useCallback(() => {
        if (!signedIn) return;
        void fetchJson('GET', '/notifications/unread')
            .then(async (response) => (response.ok ? ((await response.json()) as { unread: number }) : null))
            .then((answer) => answer && setCount(answer.unread))
            .catch(() => undefined);
    }, [signedIn]);

    useChannel(me ? `private-users.${me.id}` : null, { 'notifications.changed': refresh });
    useResume(refresh);

    const shown = count >= 100 ? '99+' : String(count);
    const label = count === 0 ? 'Notifications' : `Notifications, ${count >= 100 ? 'more than 99' : count} unread`;

    return (
        <Link
            href="/notifications"
            className={buttonClass('ghost', 'k-button--icon k-bell')}
            aria-label={label}
            aria-current={current}
        >
            <Icon name="bell" />
            {count > 0 ? (
                <span className="k-bell__count" aria-hidden="true">
                    {shown}
                </span>
            ) : null}
        </Link>
    );
}

export const KIND_ICON: Record<NotificationKind, IconName> = {
    follow: 'users',
    reaction: 'heart',
    comment: 'message',
    reply: 'message',
    mention: 'user',
    oshi_birthday: 'cake',
    message: 'message',
    group_added: 'users',
    club: 'users',
    page: 'star',
    event: 'calendar',
};

const thing = (item: AppNotification) => (item.comment_id !== null ? 'comment' : 'post');

/** Kinds with an actor. 推し birthdays and club, page and event news have none and read `summary`. */
const VERB: Record<
    Exclude<NotificationKind, 'oshi_birthday' | 'club' | 'page' | 'event'>,
    (item: AppNotification) => string
> = {
    follow: () => 'followed you',
    reaction: (item) => `reacted to your ${thing(item)}`,
    comment: () => 'commented on your post',
    reply: () => 'replied to your comment',
    mention: (item) => `mentioned you in a ${thing(item)}`,
    message: (item) =>
        item.conversation?.group
            ? 'wrote in a group chat'
            : item.conversation?.request
              ? 'wants to message you'
              : 'sent you a message',
    group_added: (item) => (item.conversation?.request ? 'invited you to a group chat' : 'added you to a group chat'),
};

/** One group: who, what, when, and the fan's own words it's about. Opening it marks it read. */
export function NotificationItem({ item, onRead }: { item: AppNotification; onRead: (id: number) => void }) {
    function open() {
        if (item.read) return;
        onRead(item.id);
        // The visit goes ahead either way; a failed mark just leaves it unread for next time.
        send('post', '/notifications/read', { id: item.id }).catch(() => undefined);
    }

    return (
        <li className="k-notice" data-unread={item.read ? undefined : ''}>
            <Link href={item.url} className="k-notice__link" onClick={open}>
                <span className="k-notice__face" aria-hidden="true">
                    {item.actor ? (
                        <Avatar src={item.actor.avatar_url} name={item.actor.name} size={40} />
                    ) : item.character?.image_url ? (
                        <img
                            src={item.character.image_url}
                            alt=""
                            referrerPolicy="no-referrer"
                            loading="lazy"
                            className="k-notice__portrait"
                        />
                    ) : (
                        <span className="k-notice__glyph">
                            <Icon name={KIND_ICON[item.kind]} size={18} />
                        </span>
                    )}
                    <span className="k-notice__kind">
                        <Icon name={KIND_ICON[item.kind]} size={12} />
                    </span>
                </span>
                <span className="k-notice__body">
                    <span className="k-notice__text">
                        {!item.actor || !(item.kind in VERB) ? (
                            item.character ? (
                                <>
                                    It's <strong>{item.character.name}</strong>'s birthday today.{' '}
                                    <span className="font-jp">お誕生日おめでとう</span>, your 推し!
                                </>
                            ) : (
                                item.summary
                            )
                        ) : (
                            <>
                                <strong>{item.actor.name}</strong>
                                {item.others > 0
                                    ? ` and ${item.others} ${item.others === 1 ? 'other' : 'others'}`
                                    : ''}{' '}
                                {VERB[item.kind as keyof typeof VERB](item)}
                            </>
                        )}
                    </span>
                    {item.excerpt ? <span className="k-notice__excerpt">{item.excerpt}</span> : null}
                    <time className="k-notice__time" dateTime={item.at}>
                        {timeAgo(item.at)}
                    </time>
                </span>
                {item.read ? null : <span className="sr-only">Unread</span>}
            </Link>
        </li>
    );
}
