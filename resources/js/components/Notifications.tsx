import { Link, usePage } from '@inertiajs/react';
import { Avatar, Icon, buttonClass } from '@koma/ui';
import type { IconName } from '@koma/ui';

import { timeAgo } from '@/components/Post';
import { send } from '@/lib/send';
import type { AppNotification, NotificationKind, SharedProps } from '@/types';

/** The header's bell, with the unread count from the shared props. */
export function NotificationBell({ current }: { current?: 'page' }) {
    const count = usePage<SharedProps>().props.unread ?? 0;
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
};

const VERB: Record<Exclude<NotificationKind, 'oshi_birthday'>, (comment: boolean) => string> = {
    follow: () => 'followed you',
    reaction: (comment) => `reacted to your ${comment ? 'comment' : 'post'}`,
    comment: () => 'commented on your post',
    reply: () => 'replied to your comment',
    mention: (comment) => `mentioned you in a ${comment ? 'comment' : 'post'}`,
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
                        {item.kind === 'oshi_birthday' || !item.actor ? (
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
                                {VERB[item.kind](item.comment_id !== null)}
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
