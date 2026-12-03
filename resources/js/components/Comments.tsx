import { Form, Link, router, usePage } from '@inertiajs/react';
import { Avatar, Button, Icon, seriesTheme } from '@koma/ui';
import { useEffect, useRef, useState } from 'react';

import { ClampedText, timeAgo } from '@/components/Post';
import { ReactionBar } from '@/components/Reactions';
import { Reporting } from '@/components/Report';
import VerifiedBadge from '@/components/VerifiedBadge';
import type { Comment, Discussion as Page, Post, Replies, SharedProps } from '@/types';

const MAX_BODY = 1000;

type Threads = Record<number, { replies: Comment[]; next: number | null }>;
type Replying = { thread: number; to: Comment };

/**
 * A post's conversation. Comments arrive just after the page (a deferred prop); a new comment
 * reloads only `discussion`, a new reply only that thread, so the reader keeps their place.
 */
export function Discussion({ post, discussion, thread }: { post: Post; discussion?: Page; thread?: Replies | null }) {
    const page = usePage<SharedProps>();
    const { auth } = page.props;
    // Keep spoilers uncovered after commenting if the reader had chosen to see them.
    const show = new URL(page.url, 'http://koma.local').searchParams.get('show') === '1';
    const query = show ? '?show=1' : '';
    const [threads, setThreads] = useState<Threads>({});
    const [replying, setReplying] = useState<Replying | null>(null);
    const [loading, setLoading] = useState(false);

    // Each thread page the server sends joins the pages before it; the comment's previews join when drawn.
    useEffect(() => {
        if (!thread) return;
        setThreads((current) => {
            const loaded = current[thread.thread]?.replies ?? [];
            return {
                ...current,
                [thread.thread]: { replies: joinReplies(loaded, thread.replies), next: thread.next },
            };
        });
    }, [thread]);

    if (post.removed) {
        return (
            <p className="k-discussion__note">
                {post.removed.held
                    ? 'Comments open once a moderator has looked at this post.'
                    : 'Comments are closed while this post is removed.'}
            </p>
        );
    }
    if (post.covered) {
        return (
            <p className="k-discussion__note">
                The comments are covered along with the post. Show it to read what people said.
            </p>
        );
    }

    const comments = discussion?.comments ?? [];

    return (
        <section className="k-discussion" id="comments" aria-labelledby="comments-title">
            <h2 className="k-discussion__head" id="comments-title">
                Comments
                <span className="k-discussion__count">{post.comments_count.toLocaleString()}</span>
            </h2>

            {auth.user ? (
                <div className="k-comment-block k-discussion__list">
                    <Composer
                        action={`/p/${post.id}/comments${query}`}
                        avatar={auth.user.avatar_url}
                        name={auth.user.name}
                        placeholder="Add a comment"
                        options={{ only: ['post', 'discussion', 'errors'], reset: ['discussion'] }}
                    />
                </div>
            ) : (
                <p className="k-discussion__note">
                    <Link href="/login" className="k-link">
                        Sign in
                    </Link>{' '}
                    to join the conversation.
                </p>
            )}

            {discussion === undefined ? (
                <p className="k-discussion__note" aria-busy="true">
                    Loading comments…
                </p>
            ) : comments.length === 0 ? (
                <p className="k-discussion__note">No comments yet. Say the first thing.</p>
            ) : (
                <div className="k-discussion__list">
                    {comments.map((comment) => {
                        const loaded = threads[comment.id];
                        const replies = loaded ? joinReplies(comment.replies, loaded.replies) : comment.replies;
                        const next = loaded ? loaded.next : comment.replies_next;
                        const hidden = Math.max(comment.replies_count - replies.length, 0);

                        return (
                            <div key={comment.id} className="k-comment-block">
                                <CommentItem
                                    comment={comment}
                                    post={post}
                                    query={query}
                                    onReply={
                                        auth.user ? () => setReplying({ thread: comment.id, to: comment }) : undefined
                                    }
                                    onDeleted={() => setThreads((current) => forget(current, comment.id))}
                                />
                                {replies.length > 0 || next || replying?.thread === comment.id ? (
                                    <div className="k-thread">
                                        {replies.map((reply) => (
                                            <CommentItem
                                                key={reply.id}
                                                comment={reply}
                                                post={post}
                                                query={query}
                                                onReply={
                                                    auth.user
                                                        ? () => setReplying({ thread: comment.id, to: reply })
                                                        : undefined
                                                }
                                                onDeleted={() => setThreads((current) => forget(current, comment.id))}
                                            />
                                        ))}
                                        {next ? (
                                            <button
                                                type="button"
                                                className="k-comment__action k-thread__more"
                                                onClick={() =>
                                                    router.reload({
                                                        only: ['thread'],
                                                        data: { thread: comment.id, after: next },
                                                        preserveUrl: true,
                                                    })
                                                }
                                            >
                                                <Icon name="chevronDown" size={14} />
                                                {hidden > 0
                                                    ? `Show ${hidden.toLocaleString()} more ${hidden === 1 ? 'reply' : 'replies'}`
                                                    : 'Show more replies'}
                                            </button>
                                        ) : null}
                                        {replying?.thread === comment.id && auth.user ? (
                                            <Composer
                                                action={`/comments/${replying.to.id}/replies${replyQuery(show, replies.at(-1)?.id)}`}
                                                avatar={auth.user.avatar_url}
                                                name={auth.user.name}
                                                placeholder={`Reply to ${replying.to.author.name}`}
                                                initial={replying.to.parent_id ? `@${replying.to.author.handle} ` : ''}
                                                options={{ only: ['post', 'thread', 'errors'], preserveUrl: true }}
                                                onDone={() => setReplying(null)}
                                                autoFocus
                                            />
                                        ) : null}
                                    </div>
                                ) : null}
                            </div>
                        );
                    })}
                </div>
            )}

            {discussion?.next ? (
                <Button
                    variant="secondary"
                    disabled={loading}
                    onClick={() =>
                        router.reload({
                            only: ['discussion'],
                            data: { before: discussion.next },
                            preserveUrl: true,
                            onStart: () => setLoading(true),
                            onFinish: () => setLoading(false),
                        })
                    }
                >
                    {loading ? 'Loading…' : 'Show older comments'}
                </Button>
            ) : null}
        </section>
    );
}

/**
 * The reply form's query: the reader's spoiler choice, and the last reply they already have, so
 * the thread reloads from there and the new reply follows it, however long the thread is.
 */
function replyQuery(show: boolean, after: number | undefined): string {
    const params = new URLSearchParams();
    if (show) params.set('show', '1');
    if (after) params.set('after', String(after));
    const query = params.toString();

    return query ? `?${query}` : '';
}

/** Two lists of a thread's replies as one, oldest first, each reply once. */
function joinReplies(shown: Comment[], more: Comment[]): Comment[] {
    const byId = new Map([...shown, ...more].map((reply) => [reply.id, reply]));
    return [...byId.values()].sort((a, b) => a.id - b.id);
}

function forget(threads: Threads, id: number): Threads {
    const rest = { ...threads };
    delete rest[id];
    return rest;
}

function CommentItem({
    comment,
    post,
    query,
    onReply,
    onDeleted,
}: {
    comment: Comment;
    post: Post;
    query: string;
    onReply?: () => void;
    onDeleted: () => void;
}) {
    const [confirming, setConfirming] = useState(false);
    const [busy, setBusy] = useState(false);
    const reply = comment.parent_id !== null;
    const own = comment.is_own ? 'Delete your comment?' : 'Delete this comment from your post?';
    const signedIn = usePage<SharedProps>().props.auth.user !== null;

    return (
        <article className="k-comment" data-reply={reply || undefined} aria-label={`Comment by ${comment.author.name}`}>
            <Link href={`/@${comment.author.handle}`} tabIndex={-1} aria-hidden="true">
                <Avatar src={comment.author.avatar_url} name={comment.author.name} size={reply ? 26 : 32} />
            </Link>
            <div className="k-comment__main">
                <header className="k-comment__head">
                    <Link href={`/@${comment.author.handle}`} className="k-comment__name">
                        <span>{comment.author.name}</span>
                        {comment.author.verified ? <VerifiedBadge size={13} /> : null}
                    </Link>
                    <span className="k-comment__meta">
                        <span>@{comment.author.handle}</span>
                        <span aria-hidden="true">·</span>
                        <time dateTime={comment.posted_at} title={new Date(comment.posted_at).toLocaleString()}>
                            {timeAgo(comment.posted_at)}
                        </time>
                    </span>
                </header>

                {comment.covered ? (
                    <p className="k-comment__covered" style={seriesTheme(post.series?.theme_colour)}>
                        <Icon name="eyeOff" size={14} />
                        <span>A spoiler, covered until you&rsquo;ve seen it.</span>
                        <Link href={`/p/${post.id}?show=1#comments`} preserveScroll>
                            Show spoilers here
                        </Link>
                    </p>
                ) : comment.body ? (
                    <ClampedText text={comment.body} lines={8} className="k-comment__text" />
                ) : null}

                {comment.removed ? null : (
                    <ReactionBar
                        url={`/comments/${comment.id}/reaction`}
                        counts={comment.reactions}
                        mine={comment.my_reaction}
                    />
                )}

                <div className="k-comment__actions">
                    {comment.spoiler && !comment.covered ? (
                        <span className="k-comment__action k-comment__spoiler">
                            <Icon name="eyeOff" size={13} />
                            Spoiler
                        </span>
                    ) : null}
                    {onReply ? (
                        <button type="button" className="k-comment__action" onClick={onReply}>
                            <Icon name="message" size={14} />
                            Reply
                        </button>
                    ) : null}
                    {comment.can_delete && !confirming ? (
                        <button
                            type="button"
                            className="k-comment__action"
                            data-danger
                            onClick={() => setConfirming(true)}
                        >
                            <Icon name="trash" size={14} />
                            Delete
                        </button>
                    ) : null}
                    {signedIn && !comment.is_own && !confirming ? (
                        <Reporting
                            target={{ type: 'comment', id: comment.id, label: reply ? 'this reply' : 'this comment' }}
                        >
                            {(open) => (
                                <button type="button" className="k-comment__action" onClick={open}>
                                    <Icon name="flag" size={14} />
                                    Report
                                </button>
                            )}
                        </Reporting>
                    ) : null}
                    {confirming ? (
                        <span className="k-post__confirm" style={{ marginLeft: 8 }}>
                            <span className="k-post__confirm-label">{reply ? own : `${own} Its replies go too.`}</span>
                            <Button size="sm" variant="ghost" onClick={() => setConfirming(false)}>
                                Keep
                            </Button>
                            <Button
                                size="sm"
                                variant="danger"
                                disabled={busy}
                                onClick={() => {
                                    setBusy(true);
                                    router.delete(`/comments/${comment.id}${query}`, {
                                        only: ['post', 'discussion'],
                                        reset: ['discussion'],
                                        preserveScroll: true,
                                        preserveState: true,
                                        onSuccess: onDeleted,
                                        onFinish: () => setBusy(false),
                                    });
                                }}
                            >
                                Delete
                            </Button>
                        </span>
                    ) : null}
                </div>
            </div>
        </article>
    );
}

/** Writes a comment or a reply. Submitting reloads only the props named in `options`. */
function Composer({
    action,
    avatar,
    name,
    placeholder,
    initial = '',
    options,
    onDone,
    autoFocus = false,
}: {
    action: string;
    avatar: string | null;
    name: string;
    placeholder: string;
    initial?: string;
    options: { only: string[]; reset?: string[]; preserveUrl?: boolean };
    onDone?: () => void;
    autoFocus?: boolean;
}) {
    const [body, setBody] = useState(initial);
    const field = useRef<HTMLTextAreaElement>(null);
    const left = MAX_BODY - body.length;

    useEffect(() => {
        if (!autoFocus || !field.current) return;
        field.current.focus();
        field.current.setSelectionRange(initial.length, initial.length);
    }, [autoFocus, initial]);

    return (
        <Form
            action={action}
            method="post"
            options={{ ...options, preserveScroll: true, preserveState: true }}
            onSuccess={() => {
                setBody('');
                onDone?.();
            }}
            resetOnSuccess
            className="k-composer"
        >
            {({ errors, processing }) => (
                <>
                    <Avatar src={avatar} name={name} size={32} />
                    <div className="k-composer__main">
                        <textarea
                            ref={field}
                            name="body"
                            className="k-textarea"
                            rows={2}
                            maxLength={MAX_BODY}
                            placeholder={placeholder}
                            aria-label={placeholder}
                            aria-invalid={errors.body ? true : undefined}
                            value={body}
                            onChange={(event) => setBody(event.target.value)}
                            onKeyDown={(event) => {
                                if (event.key === 'Enter' && (event.metaKey || event.ctrlKey)) {
                                    event.currentTarget.form?.requestSubmit();
                                }
                            }}
                        />
                        {errors.body ? <p className="k-composer__error">{errors.body}</p> : null}
                        <div className="k-composer__row">
                            <label className="k-composer__spoiler">
                                <input type="checkbox" name="spoiler" value="1" />
                                <Icon name="eyeOff" size={14} />
                                Spoiler
                            </label>
                            {left < 200 ? <span className="k-composer__left">{left}</span> : null}
                            {onDone ? (
                                <Button size="sm" variant="ghost" type="button" onClick={onDone}>
                                    Cancel
                                </Button>
                            ) : null}
                            <Button size="sm" type="submit" disabled={processing || body.trim() === ''}>
                                {processing ? 'Sending…' : initial || onDone ? 'Reply' : 'Comment'}
                            </Button>
                        </div>
                    </div>
                </>
            )}
        </Form>
    );
}
