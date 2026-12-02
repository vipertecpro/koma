import { Head, Link, router, usePage } from '@inertiajs/react';
import { Avatar, Button, Panel, buttonClass, formatCount } from '@koma/ui';

import VerifiedBadge from '@/components/VerifiedBadge';
import AppLayout from '@/layouts/AppLayout';
import SiteLayout from '@/layouts/SiteLayout';
import type { Profile, SharedProps } from '@/types';

/** A profile is a volume cover: the name in heavy gothic, the counts along the spine. */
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
    const Layout = auth.user ? AppLayout : SiteLayout;
    const years = Math.max(
        1,
        new Date().getFullYear() - Number(profile.joined.split(' ').pop() ?? new Date().getFullYear()) + 1,
    );

    return (
        <Layout>
            <Head title={`${profile.name} (@${profile.handle})`} />
            <div className={auth.user ? '' : 'mx-auto max-w-3xl px-[max(16px,env(safe-area-inset-left))] py-8'}>
                <Panel className="overflow-hidden">
                    <div
                        className="k-tone h-40 bg-raised bg-cover bg-center sm:h-52"
                        style={profile.cover_url ? { backgroundImage: `url(${profile.cover_url})` } : undefined}
                    />
                    <div className="grid gap-4 px-5 pb-5 sm:grid-cols-[auto_1fr_auto] sm:items-end">
                        <div className="-mt-12">
                            <Avatar src={profile.avatar_url} name={profile.name} size={104} />
                        </div>
                        <div className="min-w-0">
                            <p className="font-dot text-xs text-pencil">
                                VOL. {String(years).padStart(2, '0')} · JOINED {profile.joined.toUpperCase()}
                            </p>
                            <h1 className="flex flex-wrap items-center gap-2 font-display text-[clamp(28px,5vw,40px)] leading-tight">
                                {profile.name}
                                {profile.verified ? <VerifiedBadge size={24} /> : null}
                            </h1>
                            <p className="text-pencil">
                                @{profile.handle}
                                {profile.pronouns ? ` · ${profile.pronouns}` : ''}
                            </p>
                        </div>
                        <div>
                            {is_self ? (
                                <Link href="/settings/profile" className={buttonClass()}>
                                    Edit profile
                                </Link>
                            ) : auth.user ? (
                                <Button
                                    variant={following ? 'default' : 'spot'}
                                    onClick={() =>
                                        following
                                            ? router.delete(`/@${profile.handle}/follow`, { preserveScroll: true })
                                            : router.post(`/@${profile.handle}/follow`, {}, { preserveScroll: true })
                                    }
                                >
                                    {following ? 'Following' : 'Follow'}
                                </Button>
                            ) : (
                                <Link href="/join" className={buttonClass('spot')}>
                                    Join to follow
                                </Link>
                            )}
                        </div>
                    </div>
                    {profile.bio ? <p className="px-5 pb-4 text-lg">{profile.bio}</p> : null}
                    {profile.links.length ? (
                        <ul className="flex flex-wrap gap-3 px-5 pb-4 text-sm">
                            {profile.links.map((link) => (
                                <li key={link.url}>
                                    <a href={link.url} rel="me nofollow noopener" target="_blank">
                                        {link.label}
                                    </a>
                                </li>
                            ))}
                        </ul>
                    ) : null}
                    <div className="flex gap-6 border-t-[2.5px] border-ink bg-ink px-5 py-3 text-paper">
                        <Link href={`/@${profile.handle}/followers`} className="text-paper no-underline">
                            <b className="font-dot text-lg">{formatCount(profile.followers_count)}</b> followers
                        </Link>
                        <Link href={`/@${profile.handle}/following`} className="text-paper no-underline">
                            <b className="font-dot text-lg">{formatCount(profile.following_count)}</b> following
                        </Link>
                        <Link href={`/@${profile.handle}/watchlist`} className="ml-auto text-paper no-underline">
                            Watchlist →
                        </Link>
                    </div>
                </Panel>

                {profile.favourite_genres.length ? (
                    <div className="mt-6 flex flex-wrap gap-2">
                        {profile.favourite_genres.map((genre) => (
                            <span key={genre} className="k-chip">
                                {genre}
                            </span>
                        ))}
                    </div>
                ) : null}

                <nav className="k-tabs mt-8" aria-label="Profile">
                    <span className="k-tab" aria-current="page">
                        Posts
                    </span>
                    <span className="k-tab">Reels</span>
                    <span className="k-tab">Gallery</span>
                    <span className="k-tab">Watchlist</span>
                </nav>
                <Panel tone="light" className="grid min-h-40 place-items-center p-8 text-center">
                    <p className="font-hand text-xl">Posts arrive in milestone 3. Nothing has been drawn here yet!</p>
                </Panel>
            </div>
        </Layout>
    );
}
