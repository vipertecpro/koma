import { Link, router, usePage } from '@inertiajs/react';
import { Avatar, Button, EmptyState, Icon, formatCount, seriesTheme } from '@koma/ui';
import { Fragment, useLayoutEffect, useRef, useState } from 'react';
import type { CSSProperties, ReactNode } from 'react';

import { PreviewLink } from '@/components/PreviewLink';
import { ReactionBar, SaveButton } from '@/components/Reactions';
import { Reporting } from '@/components/Report';
import VerifiedBadge from '@/components/VerifiedBadge';
import { segments } from '@/lib/hashtags';
import type { Post, PostPicture, SharedProps } from '@/types';

/** "now", "5m", "3h", "2d", then a date: short enough for a post's header. */
export function timeAgo(iso: string, now = Date.now()): string {
    const seconds = Math.max(0, (now - Date.parse(iso)) / 1000);
    if (seconds < 60) return 'now';
    if (seconds < 3600) return `${Math.floor(seconds / 60)}m`;
    if (seconds < 86_400) return `${Math.floor(seconds / 3600)}h`;
    if (seconds < 7 * 86_400) return `${Math.floor(seconds / 86_400)}d`;

    const date = new Date(iso);
    return date.toLocaleDateString('en-GB', {
        day: 'numeric',
        month: 'short',
        ...(date.getFullYear() === new Date(now).getFullYear() ? {} : { year: 'numeric' }),
    });
}

/**
 * Post text with its web addresses and hashtags as links (track A: `lib/hashtags` reads it the
 * way the server does). React escapes the rest, so nothing else is markup.
 */
export function PostText({ text, className = 'k-post__text' }: { text: string; className?: string }) {
    return (
        <p className={className}>
            {segments(text).map((part, index) =>
                part.kind === 'url' ? (
                    <a
                        key={index}
                        href={part.text}
                        rel="nofollow ugc noopener noreferrer"
                        target="_blank"
                        className="k-link"
                    >
                        {shorten(part.text)}
                    </a>
                ) : part.kind === 'mention' ? (
                    <Link key={index} href={`/@${part.handle}`} className="k-link k-hashtag">
                        {part.text}
                    </Link>
                ) : part.kind === 'tag' ? (
                    <Link key={index} href={`/tags/${encodeURIComponent(part.tag)}`} className="k-link k-hashtag">
                        {part.text}
                    </Link>
                ) : (
                    <Fragment key={index}>{part.text}</Fragment>
                ),
            )}
        </p>
    );
}

/**
 * Text cut to a few lines in a feed or a thread, with the rest a tap away. The button appears
 * only when something is actually hidden.
 */
export function ClampedText({ text, lines, className }: { text: string; lines: number; className?: string }) {
    const box = useRef<HTMLDivElement>(null);
    const [open, setOpen] = useState(false);
    const [cut, setCut] = useState(false);

    useLayoutEffect(() => {
        const paragraph = box.current?.firstElementChild;
        setCut(paragraph ? paragraph.scrollHeight > paragraph.clientHeight + 1 : false);
    }, [text]);

    return (
        <div
            ref={box}
            className="k-clamp"
            data-open={open || undefined}
            style={{ '--k-clamp-lines': lines } as CSSProperties}
        >
            <PostText text={text} className={className} />
            {cut && !open ? (
                <button type="button" className="k-clamp__more" onClick={() => setOpen(true)}>
                    Show more
                </button>
            ) : null}
        </div>
    );
}

function shorten(url: string): string {
    const bare = url.replace(/^https?:\/\/(www\.)?/, '');
    return bare.length > 42 ? `${bare.slice(0, 40)}…` : bare;
}

export function PostCard({
    post,
    large = false,
    readOnly = false,
}: {
    post: Post;
    large?: boolean;
    readOnly?: boolean;
}) {
    // Track A: resting on the series opens its preview card (docs/15).
    const about = post.series ? (
        <PreviewLink
            kind="series"
            slug={post.series.slug}
            href={post.episode ? `/series/${post.series.slug}/ep/${post.episode}` : `/series/${post.series.slug}`}
            className="k-post__about"
            style={seriesTheme(post.series.theme_colour)}
        >
            <span className="k-post__dot" aria-hidden="true" />
            <span className="truncate">{post.series.title}</span>
            {post.episode ? <span className="k-num shrink-0">· Ep {post.episode}</span> : null}
        </PreviewLink>
    ) : null;

    // Track C (community): a page's post speaks as the page. Only its author and staff get the
    // writer's handle, shown as "by @handle".
    const who = post.page
        ? { href: `/pages/${post.page.slug}`, name: post.page.name, verified: post.page.verified, avatar: null }
        : {
              href: `/@${post.author.handle}`,
              name: post.author.name,
              verified: post.author.verified,
              avatar: post.author.avatar_url,
          };

    return (
        <article className="k-post" data-large={large || undefined} aria-labelledby={`post-${post.id}-author`}>
            <Link href={who.href} className="k-post__avatar" tabIndex={-1} aria-hidden="true">
                <Avatar src={who.avatar} name={who.name} size={large ? 48 : 40} />
            </Link>
            <div className="k-post__main">
                <header className="k-post__head">
                    <Link href={who.href} className="k-post__name" id={`post-${post.id}-author`}>
                        <span className="truncate">{who.name}</span>
                        {who.verified ? <VerifiedBadge size={15} /> : null}
                    </Link>
                    <span className="k-post__meta">
                        {post.author.handle ? (
                            <span className="truncate">
                                {post.page ? 'by ' : ''}@{post.author.handle}
                            </span>
                        ) : null}
                        {post.author.handle ? <span aria-hidden="true">·</span> : null}
                        <Link href={`/p/${post.id}`} className="k-post__time">
                            <time dateTime={post.posted_at} title={new Date(post.posted_at).toLocaleString()}>
                                {timeAgo(post.posted_at)}
                            </time>
                        </Link>
                    </span>
                    {post.is_own ? !post.removed ? <OwnMenu post={post} /> : null : <ReportPost post={post} />}
                </header>

                {post.removed ? (
                    <p className="k-post__removed" role="status">
                        <Icon name="shield" size={15} />
                        {/* Track B (safety): a post Koma's rules hold waits for a moderator. */}
                        {post.removed.held ? (
                            <span>
                                Only you can see this until a moderator has looked at it: something in it matched one of
                                Koma's rules.
                            </span>
                        ) : (
                            <span>
                                Only you can see this: Koma's moderators removed it
                                {post.removed.reason ? ` (“${post.removed.reason}”)` : ''}.
                                {post.pictures_count > 0 && post.pictures.length === 0
                                    ? ' Its pictures are no longer shown anywhere.'
                                    : ''}
                            </span>
                        )}
                    </p>
                ) : null}

                {post.covered ? (
                    <Tape post={post} />
                ) : (
                    <>
                        {post.body ? (
                            large ? (
                                <PostText text={post.body} />
                            ) : (
                                <ClampedText text={post.body} lines={12} />
                            )
                        ) : null}
                        {post.pictures.length > 0 ? <Pictures pictures={post.pictures} /> : null}
                    </>
                )}

                {post.removed ? null : (
                    <ReactionBar
                        url={`/p/${post.id}/reaction`}
                        counts={post.reactions}
                        mine={post.my_reaction}
                        readOnly={readOnly}
                    />
                )}

                <footer className="k-post__foot">
                    {/* Track C (community): the club it was posted in. */}
                    {post.club ? (
                        <Link href={`/clubs/${post.club.slug}`} className="k-post__about">
                            <Icon name={post.club.private ? 'lock' : 'users'} size={13} />
                            <span className="truncate">{post.club.name}</span>
                        </Link>
                    ) : null}
                    {about}
                    {post.spoiler && !post.covered ? (
                        <span className="k-chip k-chip--warn">
                            <Icon name="eyeOff" size={13} />
                            Spoiler
                        </span>
                    ) : null}
                    {large ? null : (
                        <Link
                            href={`/p/${post.id}#comments`}
                            className="k-post__count"
                            aria-label={`${post.comments_count} ${post.comments_count === 1 ? 'comment' : 'comments'}`}
                        >
                            <Icon name="message" size={15} />
                            {post.comments_count > 0 ? formatCount(post.comments_count) : null}
                        </Link>
                    )}
                    {post.removed || readOnly ? null : <SaveButton postId={post.id} saved={post.saved} />}
                </footer>
            </div>
        </article>
    );
}

/**
 * A covered spoiler: hazard tape in the series' colour, and nothing of the post underneath,
 * because the server didn't send it. Reading it is a deliberate step to the post's own page.
 */
function Tape({ post }: { post: Post }) {
    const what = post.series
        ? `${post.series.title}${post.episode ? ` episode ${post.episode}` : ''}`
        : 'something you may not have seen';

    return (
        <div className="k-tape" style={seriesTheme(post.series?.theme_colour)}>
            <span className="k-tape__jp" lang="ja">
                ネタバレ注意
            </span>
            <span className="k-tape__title">
                {/* The home feed also covers unmarked posts about episodes you haven't reached;
                    their author made no spoiler claim, so the tape doesn't make one for them. */}
                {post.spoiler || !post.episode ? `Spoiler for ${what}` : `About ${what}, which you haven't watched`}
            </span>
            <span className="k-tape__hint">
                {post.pictures_count > 0
                    ? `Text and ${post.pictures_count === 1 ? 'a picture' : `${post.pictures_count} pictures`}, covered until you've seen it.`
                    : "Covered until you've seen it."}
            </span>
            <Link href={`/p/${post.id}?show=1`} className="k-tape__reveal" preserveScroll>
                <Icon name="eye" size={15} />
                Show anyway
            </Link>
        </div>
    );
}

/** One to four pictures, laid out by count, each opening full size in a dialog. */
function Pictures({ pictures }: { pictures: PostPicture[] }) {
    const dialog = useRef<HTMLDialogElement>(null);
    const [open, setOpen] = useState<PostPicture | null>(null);
    const single = pictures.length === 1 ? pictures[0] : null;

    const show = (picture: PostPicture) => {
        setOpen(picture);
        dialog.current?.showModal();
    };

    return (
        <>
            <div className="k-post__pictures" data-count={pictures.length}>
                {pictures.map((picture, index) => (
                    <button
                        key={picture.url}
                        type="button"
                        className="k-post__picture"
                        style={{
                            backgroundColor: picture.colour,
                            ...(single ? { aspectRatio: `${Math.max(picture.width / picture.height, 0.75)}` } : {}),
                        }}
                        onClick={() => show(picture)}
                        aria-label={picture.alt ? `Open picture: ${picture.alt}` : `Open picture ${index + 1}`}
                    >
                        <img
                            src={picture.url}
                            alt={picture.alt}
                            width={picture.width}
                            height={picture.height}
                            loading="lazy"
                            decoding="async"
                        />
                    </button>
                ))}
            </div>
            <dialog
                ref={dialog}
                className="k-lightbox"
                onClose={() => setOpen(null)}
                onClick={(event) => {
                    if (event.target === event.currentTarget) dialog.current?.close();
                }}
            >
                {open ? (
                    <>
                        <img src={open.url} alt={open.alt} width={open.width} height={open.height} />
                        {open.alt ? <p className="k-lightbox__alt">{open.alt}</p> : null}
                    </>
                ) : null}
                <form method="dialog">
                    <button type="submit" className="k-lightbox__close" aria-label="Close">
                        <Icon name="x" size={20} />
                    </button>
                </form>
            </dialog>
        </>
    );
}

/** Someone else's post, for a signed-in fan: a flag that opens the report sheet. */
function ReportPost({ post }: { post: Post }) {
    const signedIn = usePage<SharedProps>().props.auth.user !== null;
    if (!signedIn) return null;

    return (
        <Reporting target={{ type: 'post', id: post.id, label: 'this post' }}>
            {(open) => (
                <button
                    type="button"
                    className="k-post__menu"
                    onClick={open}
                    aria-label="Report this post"
                    title="Report"
                >
                    <Icon name="flag" size={16} />
                </button>
            )}
        </Reporting>
    );
}

/** Delete, confirmed in place: a browser confirm() box would block the whole page. */
function OwnMenu({ post }: { post: Post }) {
    const [confirming, setConfirming] = useState(false);
    const [busy, setBusy] = useState(false);

    if (confirming) {
        return (
            <span className="k-post__confirm">
                <span className="k-post__confirm-label">Delete for good?</span>
                <Button size="sm" variant="ghost" onClick={() => setConfirming(false)}>
                    Keep
                </Button>
                <Button
                    size="sm"
                    variant="danger"
                    disabled={busy}
                    onClick={() => {
                        setBusy(true);
                        router.delete(`/p/${post.id}`, { onFinish: () => setBusy(false) });
                    }}
                >
                    Delete
                </Button>
            </span>
        );
    }

    return (
        <button
            type="button"
            className="k-post__menu"
            onClick={() => setConfirming(true)}
            aria-label="Delete this post"
            title="Delete"
        >
            <Icon name="trash" size={16} />
        </button>
    );
}

/** A list of posts that grows in place: the next page is merged onto the end. */
export function PostList({ posts, older, empty }: { posts: Post[]; older: number | null; empty: ReactNode }) {
    const [loading, setLoading] = useState(false);

    if (posts.length === 0) {
        return <>{empty}</>;
    }

    return (
        <div className="k-post-feed">
            <div className="k-post-list">
                {posts.map((post) => (
                    <PostCard key={post.id} post={post} />
                ))}
            </div>
            {older ? (
                <Button
                    variant="secondary"
                    disabled={loading}
                    onClick={() =>
                        router.reload({
                            only: ['posts', 'older'],
                            data: { before: older },
                            onStart: () => setLoading(true),
                            onFinish: () => setLoading(false),
                        })
                    }
                >
                    {loading ? 'Loading…' : 'Show older posts'}
                </Button>
            ) : null}
        </div>
    );
}

export function NoPosts({ title, children, action }: { title: string; children?: ReactNode; action?: ReactNode }) {
    return (
        <EmptyState title={title} action={action}>
            {children}
        </EmptyState>
    );
}
