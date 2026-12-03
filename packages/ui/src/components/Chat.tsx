import { Avatar } from './Brand';
import { Icon } from './Icon';

/** A message as the website and the app receive it. Events carry a ready-made description. */
export interface ChatMessage {
    id: number;
    author_id: number | null;
    by_me: boolean;
    kind: 'text' | 'event';
    text: string | null;
    event: { kind: string; description: string } | null;
    at: string;
    expires_at: string | null;
}

export interface ChatPerson {
    id: number;
    name: string;
    handle: string;
    avatar_url: string | null;
}

export interface ChatSeen {
    user_id: number;
    message_id: number;
}

/**
 * Whether a message is shouted: at least four cased letters and every one a capital. Short
 * shouts burst; a long one in capitals stays a normal balloon, since a wall of text in a burst
 * is hard to read.
 */
export function isShout(text: string): boolean {
    const cased = Array.from(text).filter((letter) => letter.toLowerCase() !== letter.toUpperCase());

    return cased.length >= 4 && text.length <= 140 && cased.every((letter) => letter === letter.toUpperCase());
}

const HOUR = 60 * 60 * 1000;

function stamp(iso: string, now = new Date()): string {
    const at = new Date(iso);
    const time = at.toLocaleTimeString(undefined, { hour: '2-digit', minute: '2-digit' });
    const days = Math.floor((now.setHours(0, 0, 0, 0) - new Date(iso).setHours(0, 0, 0, 0)) / (24 * HOUR));
    if (days === 0) return `Today ${time}`;
    if (days === 1) return `Yesterday ${time}`;
    if (days < 7) return `${at.toLocaleDateString(undefined, { weekday: 'long' })} ${time}`;

    return `${at.toLocaleDateString(undefined, { day: 'numeric', month: 'short' })} ${time}`;
}

function timer(expiresAt: string): string {
    const hours = Math.max(0, (new Date(expiresAt).getTime() - Date.now()) / HOUR);

    return hours >= 24 ? `${Math.round(hours / 24)}d` : hours >= 1 ? `${Math.round(hours)}h` : '<1h';
}

/**
 * A conversation's messages, oldest first. Runs from the same person share one tail; a gap of an
 * hour or more gets a time; in a group, each run is labelled with its writer. Under your last
 * message: "Seen" in a one-to-one conversation, "Seen by 3" in a group.
 */
export function ChatThread({
    messages,
    people,
    seen,
    group,
    typing,
    onReport,
}: {
    messages: ChatMessage[];
    people: ChatPerson[];
    seen: ChatSeen[];
    group: boolean;
    typing: string[];
    /** Offers a flag beside each message from someone else, which the page answers with its report sheet. */
    onReport?: (message: ChatMessage) => void;
}) {
    const byId = new Map(people.map((person) => [person.id, person]));
    const lastMine = [...messages].reverse().find((message) => message.by_me && message.kind === 'text');
    const seenBy = lastMine ? seen.filter((entry) => entry.message_id >= lastMine.id).length : 0;

    return (
        <div className="k-chat" role="log" aria-label="Messages">
            {messages.map((message, index) => {
                const previous = messages[index - 1];
                const next = messages[index + 1];
                const gap = !previous || new Date(message.at).getTime() - new Date(previous.at).getTime() >= HOUR;
                const time = gap ? (
                    <time className="k-chat__time" dateTime={message.at}>
                        {stamp(message.at)}
                    </time>
                ) : null;

                if (message.kind === 'event' || message.text === null) {
                    return (
                        <div key={message.id} className="contents">
                            {time}
                            <p className="k-chat__event">{message.event?.description ?? 'Something changed'}</p>
                        </div>
                    );
                }

                const sameAsPrevious = !gap && previous?.kind === 'text' && previous.author_id === message.author_id;
                const endsRun =
                    !next ||
                    next.kind !== 'text' ||
                    next.author_id !== message.author_id ||
                    new Date(next.at).getTime() - new Date(message.at).getTime() >= HOUR;
                const author = message.author_id ? byId.get(message.author_id) : undefined;
                const shout = isShout(message.text);

                return (
                    <div key={message.id} className="contents">
                        {time}
                        {group && !message.by_me && !sameAsPrevious ? (
                            <span className="k-chat__author">{author?.name ?? 'Someone'}</span>
                        ) : null}
                        <div className="k-chat__row" data-mine={message.by_me || undefined}>
                            {group && !message.by_me ? (
                                endsRun ? (
                                    <Avatar src={author?.avatar_url} name={author?.name ?? '?'} size={28} />
                                ) : (
                                    <span className="w-7 shrink-0" />
                                )
                            ) : null}
                            <p
                                className="k-balloon m-0"
                                data-tail={(endsRun && !shout) || undefined}
                                data-shout={shout || undefined}
                                data-whisper={message.expires_at ? true : undefined}
                                title={new Date(message.at).toLocaleString()}
                                dir="auto"
                            >
                                {shout ? <span className="k-balloon__burst">{message.text}</span> : message.text}
                                {message.expires_at ? (
                                    <span
                                        className="k-balloon__timer"
                                        title={`Disappears ${new Date(message.expires_at).toLocaleString()}`}
                                    >
                                        <span className="sr-only">Disappears in </span>
                                        {timer(message.expires_at)}
                                    </span>
                                ) : null}
                            </p>
                            {onReport && !message.by_me && message.author_id !== null ? (
                                <button
                                    type="button"
                                    className="k-chat__report"
                                    onClick={() => onReport(message)}
                                    aria-label={`Report this message${author ? ` from ${author.name}` : ''}`}
                                    title="Report"
                                >
                                    <Icon name="flag" size={14} />
                                </button>
                            ) : null}
                        </div>
                        {message === lastMine && seenBy > 0 ? (
                            <span className="k-chat__note">{group ? `Seen by ${seenBy}` : 'Seen'}</span>
                        ) : null}
                    </div>
                );
            })}
            {typing.length > 0 ? (
                <div className="k-thought" role="status" aria-label={`${typing.join(', ')} typing`}>
                    <span />
                    <span />
                    <span />
                </div>
            ) : null}
        </div>
    );
}
