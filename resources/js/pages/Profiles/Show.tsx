import { Head, Link, router, usePage } from '@inertiajs/react';
import { Avatar, Button, Hanko, Icon, Portrait, buttonClass, formatCount, seriesTheme } from '@koma/ui';

import { NoPosts, PostList } from '@/components/Post';
import { PreviewLink } from '@/components/PreviewLink';
import { BlockedNotice, MutedNotice, ProfileSafetyMenu } from '@/components/ProfileSafety';
import VerifiedBadge from '@/components/VerifiedBadge';
import AppLayout from '@/layouts/AppLayout';
import type { CharacterSpotlight, Post, Profile, Relation, SharedProps } from '@/types';

/**
 * A fan's profile: cover, name, the people around them, the character they hold dearest, and
 * their posts, newest first.
 */
export default function Show({
    profile,
    following,
    is_self,
    relation,
    oshi,
    stamps,
    posts,
    older,
}: {
    profile: Profile;
    following: boolean;
    is_self: boolean;
    relation: Relation;
    oshi: CharacterSpotlight | null;
    stamps: number;
    posts: Post[];
    older: number | null;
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
                        <Link
                            href={`/@${profile.handle}/card`}
                            className={buttonClass('ghost')}
                            aria-label={`${profile.name}'s fan card`}
                        >
                            <Icon name="qr" size={16} />
                            Fan card
                        </Link>
                        {is_self ? (
                            <Link href="/settings/profile" className={buttonClass('secondary')}>
                                <Icon name="edit" size={16} />
                                Edit profile
                            </Link>
                        ) : relation.blocking ? null : auth.user ? (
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
                        {auth.user && !is_self ? (
                            <ProfileSafetyMenu id={profile.id} handle={profile.handle} relation={relation} />
                        ) : null}
                    </div>
                </div>

                {relation.blocking ? (
                    <div className="mt-6 px-1 sm:px-6">
                        <BlockedNotice handle={profile.handle} name={profile.name} />
                    </div>
                ) : (
                    <ProfileBody
                        profile={profile}
                        is_self={is_self}
                        relation={relation}
                        oshi={oshi}
                        stamps={stamps}
                        posts={posts}
                        older={older}
                    />
                )}
            </div>
        </AppLayout>
    );
}

/** Everything under a profile's header: bio, numbers, 推し, genres and posts. */
function ProfileBody({
    profile,
    is_self,
    relation,
    oshi,
    stamps,
    posts,
    older,
}: {
    profile: Profile;
    is_self: boolean;
    relation: Relation;
    oshi: CharacterSpotlight | null;
    stamps: number;
    posts: Post[];
    older: number | null;
}) {
    return (
        <>
            <div className="mt-5 grid gap-4 px-1 sm:px-6">
                {relation.muting ? <MutedNotice handle={profile.handle} /> : null}
                {profile.bio ? <p className="m-0 max-w-[60ch] text-[17px] text-pretty">{profile.bio}</p> : null}
                <div className="flex flex-wrap items-center gap-x-5 gap-y-2 text-sm text-muted">
                    <Link href={`/@${profile.handle}/followers`} className="text-muted no-underline hover:text-fg">
                        <b className="k-num font-semibold text-fg">{formatCount(profile.followers_count)}</b> followers
                    </Link>
                    <Link href={`/@${profile.handle}/following`} className="text-muted no-underline hover:text-fg">
                        <b className="k-num font-semibold text-fg">{formatCount(profile.following_count)}</b> following
                    </Link>
                    {stamps > 0 ? (
                        <span className="inline-flex items-center gap-1.5">
                            <Icon name="mapPin" size={15} />
                            <b className="k-num font-semibold text-fg">{formatCount(stamps)}</b>{' '}
                            {stamps === 1 ? 'pilgrimage' : 'pilgrimages'}
                        </span>
                    ) : null}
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
                {oshi ? <Oshi oshi={oshi} name={profile.name.split(' ')[0]} /> : null}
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
            <div className="mt-6 max-w-[760px]">
                <PostList
                    posts={posts}
                    older={older}
                    empty={
                        <NoPosts
                            title="No posts yet"
                            action={
                                is_self ? (
                                    <Link href="/create" className={buttonClass('primary', '', 'sm')}>
                                        Write your first post
                                    </Link>
                                ) : (
                                    <Link
                                        href={`/@${profile.handle}/watchlist`}
                                        className={buttonClass('secondary', '', 'sm')}
                                    >
                                        See what {profile.name.split(' ')[0]} is watching
                                    </Link>
                                )
                            }
                        >
                            {is_self
                                ? 'Reactions, theories and fan art you post show up here.'
                                : `When ${profile.name.split(' ')[0]} posts, it shows up here.`}
                        </NoPosts>
                    }
                />
            </div>
        </>
    );
}

/** The character this fan holds dearest, as a small card in that series' colour. */
function Oshi({ oshi, name }: { oshi: CharacterSpotlight; name: string }) {
    return (
        // Track A: resting on the card opens the character's preview (docs/15).
        <PreviewLink
            kind="character"
            slug={oshi.slug}
            className="k-themed grid w-fit max-w-full grid-cols-[52px_minmax(0,1fr)_auto] items-center gap-3.5 rounded-[var(--k-r-lg)] border border-[var(--k-series-line)] bg-[var(--k-series-soft)] py-2 pr-4 pl-2 text-fg no-underline"
            style={seriesTheme(oshi.series?.theme_colour)}
        >
            <Portrait
                name={oshi.name}
                native={oshi.name_native}
                src={oshi.image_url}
                colour={oshi.series?.theme_colour}
                className="rounded-[var(--k-r)]"
            />
            <span className="grid min-w-0">
                <span className="k-eyebrow">{name}'s 推し</span>
                <b className="truncate text-[15px] font-semibold">{oshi.name}</b>
                {oshi.series ? <span className="truncate text-xs text-muted">{oshi.series.title}</span> : null}
            </span>
            <Hanko glyph="推" size={34} />
        </PreviewLink>
    );
}
