import { Head, Link, router, usePage } from '@inertiajs/react';
import { Avatar, Button, Icon, buttonClass, formatCount, pop } from '@koma/ui';

import { kindLabel } from '@/components/PageTile';
import { NoPosts, PostList, PostText } from '@/components/Post';
import UpcomingEvents from '@/components/UpcomingEvents';
import VerifiedBadge from '@/components/VerifiedBadge';
import SiteLayout from '@/layouts/SiteLayout';
import type { Post, SharedProps } from '@/types';
import type { EventCard, PageDetail, PageStanding } from '@/types/community';

interface Props {
    page: PageDetail;
    standing: PageStanding;
    posts: Post[];
    older: number | null;
    events: EventCard[];
}

/** C37: a page and what it has posted. Who runs it stays private; the posts speak as the page. */
export default function Show({ page, standing, posts, older, events }: Props) {
    const signedIn = usePage<SharedProps>().props.auth.user !== null;
    const base = `/pages/${page.slug}`;

    return (
        <SiteLayout>
            <Head title={page.name} />
            <div className="k-page grid max-w-[760px] grid-cols-1 gap-8 pt-8 sm:pt-12">
                <header className="grid gap-4">
                    <div className="flex flex-wrap items-center gap-2 text-sm text-muted">
                        <Link href="/pages" className="no-underline hover:text-fg">
                            Pages
                        </Link>
                        <span aria-hidden="true">/</span>
                        <span className="k-chip">{kindLabel(page.kind)}</span>
                    </div>
                    <div className="grid gap-4 sm:grid-cols-[auto_minmax(0,1fr)] sm:items-start">
                        <Avatar src={null} name={page.name} size={72} />
                        <div className="grid min-w-0 gap-2">
                            <h1 className="m-0 flex flex-wrap items-center gap-2 text-[clamp(26px,4vw,40px)] leading-tight font-semibold tracking-[-0.03em] break-words">
                                <span className="min-w-0">{page.name}</span>
                                {page.verified ? <VerifiedBadge size={22} /> : null}
                            </h1>
                            {page.about ? <PostText text={page.about} className="max-w-prose text-muted" /> : null}
                            <p className="m-0 flex flex-wrap items-center gap-x-2 gap-y-1 text-sm text-subtle">
                                <span>
                                    <span className="k-num text-fg">{formatCount(page.followers_count)}</span>{' '}
                                    {page.followers_count === 1 ? 'follower' : 'followers'}
                                </span>
                                {page.website ? (
                                    <>
                                        <span aria-hidden="true">·</span>
                                        <a
                                            href={page.website}
                                            rel="nofollow ugc noopener noreferrer"
                                            target="_blank"
                                            className="k-link inline-flex max-w-full items-center gap-1"
                                        >
                                            <Icon name="globe" size={14} />
                                            <span className="truncate">{hostOf(page.website)}</span>
                                        </a>
                                    </>
                                ) : null}
                                {standing.role ? (
                                    <>
                                        <span aria-hidden="true">·</span>
                                        You {standing.role === 'owner' ? 'own' : 'help run'} this page
                                    </>
                                ) : null}
                            </p>
                        </div>
                    </div>
                    <div className="flex flex-wrap gap-2">
                        <FollowButton base={base} following={standing.following} signedIn={signedIn} />
                        {standing.role ? (
                            <>
                                <Link href={`/create?page=${page.slug}`} className={buttonClass('secondary')}>
                                    <Icon name="edit" size={16} />
                                    Post as the page
                                </Link>
                                <Link href={`${base}/manage`} className={buttonClass('ghost')}>
                                    <Icon name="settings" size={16} />
                                    Manage
                                </Link>
                            </>
                        ) : null}
                    </div>
                </header>

                <UpcomingEvents events={events} host={`page:${page.slug}`} canHost={standing.role !== null} />

                <section aria-labelledby="posts-heading" className="grid content-start gap-4">
                    <h2 id="posts-heading" className="m-0 text-base font-semibold tracking-tight">
                        Posts
                    </h2>
                    <PostList
                        posts={posts}
                        older={older}
                        empty={
                            <NoPosts title="Nothing posted yet">
                                {standing.role
                                    ? 'Post something as the page and it shows up here.'
                                    : 'Follow the page to see its posts when they arrive.'}
                            </NoPosts>
                        }
                    />
                </section>
            </div>
        </SiteLayout>
    );
}

function FollowButton({ base, following, signedIn }: { base: string; following: boolean; signedIn: boolean }) {
    if (!signedIn) {
        return (
            <Link href="/login" className={buttonClass('primary')}>
                Log in to follow
            </Link>
        );
    }

    if (following) {
        return (
            <Button
                variant="secondary"
                aria-pressed="true"
                onClick={() => router.delete(`${base}/follow`, { preserveScroll: true })}
            >
                Following
            </Button>
        );
    }

    return (
        <Button
            variant="primary"
            aria-pressed="false"
            onClick={(event) => {
                pop(event.currentTarget);
                router.post(`${base}/follow`, {}, { preserveScroll: true });
            }}
        >
            <Icon name="plus" size={16} />
            Follow
        </Button>
    );
}

/** The site's host for the link text, or the address itself if it doesn't parse. */
function hostOf(address: string): string {
    try {
        return new URL(address).host;
    } catch {
        return address;
    }
}
