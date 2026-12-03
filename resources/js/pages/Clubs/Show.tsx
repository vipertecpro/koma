import { Form, Head, Link, router, usePage } from '@inertiajs/react';
import { Button, Card, Icon, buttonClass, formatCount, pop, seriesTheme } from '@koma/ui';
import PersonRow from '@/components/PersonRow';
import UpcomingEvents from '@/components/UpcomingEvents';
import { NoPosts, PostList, PostText, timeAgo } from '@/components/Post';
import SiteLayout from '@/layouts/SiteLayout';
import type { Post, SharedProps } from '@/types';
import type { ClubDetail, ClubMember, ClubNotice, ClubStanding, EventCard } from '@/types/community';

interface Props {
    club: ClubDetail;
    standing: ClubStanding;
    /** Whether this visitor may read inside: always for a public club, members only for a private one. */
    readable: boolean;
    notices: ClubNotice[];
    team: ClubMember[];
    posts: Post[];
    older: number | null;
    requests_count: number | null;
    /** The next few events the club hosts, for people who can read inside. */
    events: EventCard[];
}

const roleLabel = { owner: 'Owner', moderator: 'Moderator', member: 'Member' } as const;

/** C34: a club's page. Its notice board and feed, or for a private club's outsiders, a door. */
export default function Show({ club, standing, readable, notices, team, posts, older, requests_count, events }: Props) {
    const signedIn = usePage<SharedProps>().props.auth.user !== null;
    const moderates = standing.role === 'owner' || standing.role === 'moderator';

    return (
        <SiteLayout>
            <Head title={club.name} />
            <div className="k-page grid max-w-[1040px] grid-cols-1 gap-8 pt-8 sm:pt-12 lg:grid-cols-[minmax(0,1fr)_320px]">
                <header className="grid gap-4 lg:col-span-2" style={seriesTheme(club.series?.theme_colour ?? null)}>
                    <div className="flex flex-wrap items-center gap-2 text-sm text-muted">
                        <Link href="/clubs" className="no-underline hover:text-fg">
                            Clubs
                        </Link>
                        <span aria-hidden="true">/</span>
                        {club.private ? (
                            <span className="k-chip">
                                <Icon name="lock" size={12} />
                                Private
                            </span>
                        ) : (
                            <span className="k-chip">Public</span>
                        )}
                        {club.series ? (
                            <Link href={`/series/${club.series.slug}`} className="k-post__about">
                                <span className="k-post__dot" aria-hidden="true" />
                                <span className="truncate">{club.series.title}</span>
                            </Link>
                        ) : null}
                    </div>
                    <div className="grid gap-4 md:grid-cols-[minmax(0,1fr)_auto] md:items-end">
                        <div className="min-w-0">
                            <h1 className="m-0 text-[clamp(28px,4vw,44px)] leading-tight font-semibold tracking-[-0.03em] break-words">
                                {club.name}
                            </h1>
                            {club.description ? (
                                <PostText text={club.description} className="mt-2 max-w-prose text-muted" />
                            ) : null}
                            <p className="mt-3 mb-0 flex items-center gap-2 text-sm text-subtle">
                                <Icon name="users" size={15} />
                                <span className="k-num text-fg">{formatCount(club.members_count)}</span>
                                {club.members_count === 1 ? 'member' : 'members'}
                                {standing.role ? (
                                    <>
                                        <span aria-hidden="true">·</span>
                                        You're {standing.role === 'member' ? 'a member' : `the ${standing.role}`}
                                    </>
                                ) : null}
                            </p>
                        </div>
                        <Actions club={club} standing={standing} signedIn={signedIn} requestsCount={requests_count} />
                    </div>
                </header>

                {readable ? (
                    <>
                        <section aria-labelledby="feed-heading" className="grid content-start gap-4">
                            <div className="flex items-center justify-between gap-3">
                                <h2 id="feed-heading" className="m-0 text-base font-semibold tracking-tight">
                                    Posts
                                </h2>
                                {standing.role ? (
                                    <Link
                                        href={`/create?club=${club.slug}`}
                                        className={buttonClass('secondary', '', 'sm')}
                                    >
                                        <Icon name="edit" size={14} />
                                        Post in the club
                                    </Link>
                                ) : null}
                            </div>
                            <PostList
                                posts={posts}
                                older={older}
                                empty={
                                    <NoPosts title="Nothing posted yet">
                                        {standing.role
                                            ? 'Start the conversation: post something for the club.'
                                            : 'Join to post here.'}
                                    </NoPosts>
                                }
                            />
                        </section>
                        <aside className="grid content-start gap-6">
                            <Notices notices={notices} moderates={moderates} slug={club.slug} />
                            <UpcomingEvents events={events} host={`club:${club.slug}`} canHost={moderates} />
                            <section aria-labelledby="team-heading">
                                <h2 id="team-heading" className="mt-0 mb-3 text-base font-semibold tracking-tight">
                                    Run by
                                </h2>
                                <Card padded={false} className="overflow-hidden">
                                    <ul className="m-0 list-none divide-y divide-line p-0">
                                        {team.map((member) => (
                                            <li key={member.person.id}>
                                                <PersonRow
                                                    person={member.person}
                                                    compact
                                                    note={roleLabel[member.role]}
                                                />
                                            </li>
                                        ))}
                                    </ul>
                                </Card>
                            </section>
                        </aside>
                    </>
                ) : (
                    <Card className="grid justify-items-center gap-3 py-12 text-center lg:col-span-2">
                        <Icon name="lock" size={28} />
                        <h2 className="m-0 text-lg font-semibold">Members only</h2>
                        <p className="m-0 max-w-md text-sm text-muted">
                            This is a private club. Its posts, notices and members are for members. Ask to join and a
                            moderator will let you in.
                        </p>
                    </Card>
                )}
            </div>
        </SiteLayout>
    );
}

function Actions({
    club,
    standing,
    signedIn,
    requestsCount,
}: {
    club: ClubDetail;
    standing: ClubStanding;
    signedIn: boolean;
    requestsCount: number | null;
}) {
    const membership = `/clubs/${club.slug}/membership`;

    if (!signedIn) {
        return (
            <Link href="/login" className={buttonClass('primary')}>
                Log in to join
            </Link>
        );
    }

    if (standing.role) {
        return (
            <div className="flex flex-wrap gap-2">
                {standing.role !== 'member' ? (
                    <Link href={`/clubs/${club.slug}/manage`} className={buttonClass('secondary')}>
                        <Icon name="settings" size={16} />
                        Manage
                        {requestsCount ? <span className="k-badge">{requestsCount}</span> : null}
                    </Link>
                ) : null}
                {standing.role !== 'owner' ? (
                    <Button
                        variant="secondary"
                        onClick={() => {
                            if (window.confirm(`Leave ${club.name}?`)) {
                                router.delete(membership, { preserveScroll: true });
                            }
                        }}
                    >
                        Leave
                    </Button>
                ) : null}
            </div>
        );
    }

    if (standing.requested) {
        return (
            <div className="flex flex-wrap items-center gap-2">
                <span className="k-chip">
                    <Icon name="clock" size={13} />
                    Asked to join
                </span>
                <Button variant="secondary" onClick={() => router.delete(membership, { preserveScroll: true })}>
                    Withdraw
                </Button>
            </div>
        );
    }

    if (club.private) {
        return (
            <Form
                action={membership}
                method="post"
                className="grid w-full gap-2 sm:w-80"
                options={{ preserveScroll: true }}
            >
                {({ processing, errors }) => (
                    <>
                        <label htmlFor="join-message" className="sr-only">
                            A note for the moderators
                        </label>
                        <input
                            id="join-message"
                            name="message"
                            maxLength={300}
                            placeholder="A note for the moderators (optional)"
                            className="k-input h-9 text-sm"
                        />
                        {errors.message ? <span className="k-error">{errors.message}</span> : null}
                        <Button type="submit" variant="primary" disabled={processing}>
                            Ask to join
                        </Button>
                    </>
                )}
            </Form>
        );
    }

    return (
        <Button
            variant="primary"
            onClick={(event) => {
                pop(event.currentTarget);
                router.post(membership, {}, { preserveScroll: true });
            }}
        >
            <Icon name="plus" size={16} />
            Join the club
        </Button>
    );
}

function Notices({ notices, moderates, slug }: { notices: ClubNotice[]; moderates: boolean; slug: string }) {
    return (
        <section aria-labelledby="notices-heading">
            <div className="mb-3 flex items-center justify-between gap-2">
                <h2 id="notices-heading" className="m-0 text-base font-semibold tracking-tight">
                    Notice board
                </h2>
                {moderates ? (
                    <Link
                        href={`/clubs/${slug}/manage#notices`}
                        className="text-sm text-muted no-underline hover:text-fg"
                    >
                        Post a notice
                    </Link>
                ) : null}
            </div>
            {notices.length === 0 ? (
                <p className="m-0 text-sm text-muted">No notices yet.</p>
            ) : (
                <ul className="m-0 grid list-none gap-2 p-0">
                    {notices.map((notice) => (
                        <li key={notice.id} className="k-card grid gap-1.5 p-3.5">
                            <span className="flex items-center gap-2 text-sm font-semibold">
                                {notice.pinned ? (
                                    <>
                                        <Icon name="star" size={14} />
                                        <span className="sr-only">Pinned:</span>
                                    </>
                                ) : null}
                                {notice.title}
                            </span>
                            <PostText text={notice.body} className="text-sm text-muted" />
                            <span className="text-xs text-subtle">
                                {notice.author ? `@${notice.author.handle} · ` : ''}
                                <time dateTime={notice.posted_at}>{timeAgo(notice.posted_at)}</time>
                            </span>
                        </li>
                    ))}
                </ul>
            )}
        </section>
    );
}
