import { Head, Link, router, usePage } from '@inertiajs/react';
import { Avatar, Button, EmptyState, Icon, buttonClass, formatCount } from '@koma/ui';

import VerifiedBadge from '@/components/VerifiedBadge';
import AppLayout from '@/layouts/AppLayout';
import type { Profile, SharedProps } from '@/types';

/** A fan's profile: cover, name, the people around them, and (from milestone 3) their posts. */
export default function Show({
    profile,
    following,
    is_self,
}: {
    profile: Profile;
    following: boolean;
    is_self: boolean;
}) {
    const { auth } = usePage<SharedProps>().props;

    return (
        <AppLayout>
            <Head title={`${profile.name} (@${profile.handle})`} />

            <div className="k-page pt-4 md:pt-6">
                <div
                    className="k-tone relative h-36 overflow-hidden rounded-[var(--k-r-xl)] border border-line bg-surface bg-cover bg-center sm:h-56"
                    style={profile.cover_url ? { backgroundImage: `url(${profile.cover_url})` } : undefined}
                >
                    {profile.cover_url ? null : (
                        <div className="absolute inset-0 bg-[radial-gradient(80%_120%_at_85%_0%,var(--k-accent-soft),transparent_70%)]" />
                    )}
                </div>

                <div className="grid gap-4 px-1 sm:grid-cols-[auto_1fr_auto] sm:items-end sm:px-6">
                    <div className="-mt-12 w-fit rounded-full bg-bg p-1 sm:-mt-16">
                        <Avatar src={profile.avatar_url} name={profile.name} size={112} />
                    </div>
                    <div className="grid min-w-0 gap-1 sm:pb-2">
                        <h1 className="m-0 flex flex-wrap items-center gap-2 text-[clamp(26px,4vw,36px)] leading-tight font-semibold tracking-[-0.03em]">
                            {profile.name}
                            {profile.verified ? <VerifiedBadge size={22} /> : null}
                        </h1>
                        <p className="m-0 text-muted">
                            @{profile.handle}
                            {profile.pronouns ? <span className="text-subtle"> · {profile.pronouns}</span> : null}
                        </p>
                    </div>
                    <div className="flex gap-2 sm:pb-2">
                        {is_self ? (
                            <Link href="/settings/profile" className={buttonClass('secondary')}>
                                <Icon name="edit" size={16} />
                                Edit profile
                            </Link>
                        ) : auth.user ? (
                            <Button
                                variant={following ? 'secondary' : 'primary'}
                                onClick={() =>
                                    following
                                        ? router.delete(`/@${profile.handle}/follow`, { preserveScroll: true })
                                        : router.post(`/@${profile.handle}/follow`, {}, { preserveScroll: true })
                                }
                            >
                                {following ? (
                                    <>
                                        <Icon name="check" size={16} />
                                        Following
                                    </>
                                ) : (
                                    'Follow'
                                )}
                            </Button>
                        ) : (
                            <Link href="/join" className={buttonClass('primary')}>
                                Join to follow
                            </Link>
                        )}
                    </div>
                </div>

                <div className="mt-5 grid gap-4 px-1 sm:px-6">
                    {profile.bio ? <p className="m-0 max-w-[60ch] text-[17px] text-pretty">{profile.bio}</p> : null}
                    <div className="flex flex-wrap items-center gap-x-5 gap-y-2 text-sm text-muted">
                        <Link href={`/@${profile.handle}/followers`} className="text-muted no-underline hover:text-fg">
                            <b className="k-num font-semibold text-fg">{formatCount(profile.followers_count)}</b>{' '}
                            followers
                        </Link>
                        <Link href={`/@${profile.handle}/following`} className="text-muted no-underline hover:text-fg">
                            <b className="k-num font-semibold text-fg">{formatCount(profile.following_count)}</b>{' '}
                            following
                        </Link>
                        <span className="inline-flex items-center gap-1.5">
                            <Icon name="calendar" size={15} />
                            Joined {profile.joined}
                        </span>
                        {profile.links.map((link) => (
                            <a
                                key={link.url}
                                href={link.url}
                                rel="me nofollow noopener"
                                target="_blank"
                                className="inline-flex items-center gap-1.5 text-muted no-underline hover:text-fg"
                            >
                                <Icon name="globe" size={15} />
                                {link.label}
                            </a>
                        ))}
                    </div>
                    {profile.favourite_genres.length ? (
                        <div className="flex flex-wrap gap-1.5">
                            {profile.favourite_genres.map((genre) => (
                                <Link
                                    key={genre}
                                    href={`/series?genre=${encodeURIComponent(genre)}`}
                                    className="k-chip no-underline"
                                >
                                    {genre}
                                </Link>
                            ))}
                        </div>
                    ) : null}
                </div>

                <nav className="k-tabs mt-8" aria-label="Profile">
                    <Link href={`/@${profile.handle}`} className="k-tab" aria-current="page">
                        Posts
                    </Link>
                    <Link href={`/@${profile.handle}/watchlist`} className="k-tab">
                        Watchlist
                    </Link>
                </nav>
                <div className="mt-6">
                    <EmptyState title="No posts yet">
                        Posts, fan art and clips arrive in milestone 3.{' '}
                        {is_self
                            ? 'Until then, fill in your watchlist.'
                            : `Until then, see what ${profile.name.split(' ')[0]} is watching.`}
                    </EmptyState>
                </div>
            </div>
        </AppLayout>
    );
}
