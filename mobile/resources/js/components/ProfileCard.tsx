import { Link } from '@inertiajs/react';
import { Avatar, Panel, formatCount } from '@koma/ui';
import type { ReactNode } from 'react';

import VerifiedBadge from './VerifiedBadge';
import type { Profile } from '../types';

/** A profile is a volume cover: the name in heavy gothic, the counts along the spine. */
export default function ProfileCard({ profile, action }: { profile: Profile; action?: ReactNode }) {
    const joinedYear = Number(profile.joined.split(' ').pop());
    const volume = Number.isFinite(joinedYear) ? Math.max(1, new Date().getFullYear() - joinedYear + 1) : 1;

    return (
        <>
            <Panel as="section" className="profile" aria-label={`${profile.name}'s profile`}>
                <div
                    className="profile__cover k-tone"
                    style={
                        profile.cover_url
                            ? { backgroundImage: `url(${JSON.stringify(profile.cover_url)})`, backgroundSize: 'cover' }
                            : undefined
                    }
                />
                <div className="profile__head">
                    <span className="profile__avatar">
                        <Avatar src={profile.avatar_url} name={profile.name} size={88} />
                    </span>
                    {action}
                </div>
                <div className="profile__body">
                    <p className="profile__volume k-dot">
                        VOL. {String(volume).padStart(2, '0')} · JOINED {profile.joined.toUpperCase()}
                    </p>
                    <h2 className="profile__name">
                        {profile.name}
                        {profile.verified ? <VerifiedBadge size={22} /> : null}
                    </h2>
                    <p className="profile__handle">
                        @{profile.handle}
                        {profile.pronouns ? ` · ${profile.pronouns}` : ''}
                    </p>
                    {profile.bio ? <p className="profile__bio">{profile.bio}</p> : null}
                    {profile.links.length ? (
                        <ul className="profile__links">
                            {profile.links.map((link) => (
                                <li key={link.url}>
                                    <a href={link.url} rel="me nofollow noopener" target="_blank">
                                        {link.label}
                                    </a>
                                </li>
                            ))}
                        </ul>
                    ) : null}
                </div>
                <nav className="profile__spine" aria-label="Connections">
                    <Link href={`/@${profile.handle}/followers`}>
                        <b className="k-dot">{formatCount(profile.followers_count)}</b> followers
                    </Link>
                    <Link href={`/@${profile.handle}/following`}>
                        <b className="k-dot">{formatCount(profile.following_count)}</b> following
                    </Link>
                </nav>
            </Panel>

            {profile.favourite_genres.length ? (
                <ul className="genres" aria-label="Favourite genres">
                    {profile.favourite_genres.map((genre) => (
                        <li key={genre} className="k-chip">
                            {genre}
                        </li>
                    ))}
                </ul>
            ) : null}
        </>
    );
}
