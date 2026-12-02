import { Link } from '@inertiajs/react';
import { Avatar, Icon, formatCount } from '@koma/ui';
import type { ReactNode } from 'react';

import VerifiedBadge from './VerifiedBadge';
import type { Profile } from '../types';

/** A fan's profile: their cover, the avatar over its edge, who they are, and their counts. */
export default function ProfileCard({ profile, action }: { profile: Profile; action?: ReactNode }) {
    return (
        <section className="profile k-card" aria-label={`${profile.name}'s profile`}>
            <div className="profile__cover k-tone">
                {profile.cover_url ? (
                    <img src={profile.cover_url} alt="" referrerPolicy="no-referrer" decoding="async" />
                ) : null}
            </div>

            <div className="profile__head">
                <span className="profile__avatar">
                    <Avatar src={profile.avatar_url} name={profile.name} size={84} />
                </span>
                {action}
            </div>

            <div className="profile__body">
                <h2 className="profile__name">
                    {profile.name}
                    {profile.verified ? <VerifiedBadge size={20} /> : null}
                </h2>
                <p className="profile__handle">
                    @{profile.handle}
                    {profile.pronouns ? ` · ${profile.pronouns}` : ''}
                </p>
                {profile.bio ? <p className="profile__bio">{profile.bio}</p> : null}
                {profile.links.length ? (
                    <ul className="chips" aria-label="Links">
                        {profile.links.map((link) => (
                            <li key={link.url}>
                                <a href={link.url} className="k-chip" rel="me nofollow noopener" target="_blank">
                                    <Icon name="globe" size={13} />
                                    {link.label}
                                </a>
                            </li>
                        ))}
                    </ul>
                ) : null}
                <p className="profile__joined">
                    <Icon name="calendar" size={14} />
                    Joined {profile.joined}
                </p>
            </div>

            <nav className="profile__stats" aria-label="Connections">
                <Link href={`/@${profile.handle}/followers`}>
                    <b className="k-num">{formatCount(profile.followers_count)}</b>
                    {profile.followers_count === 1 ? 'Follower' : 'Followers'}
                </Link>
                <Link href={`/@${profile.handle}/following`}>
                    <b className="k-num">{formatCount(profile.following_count)}</b>
                    Following
                </Link>
            </nav>

            {profile.favourite_genres.length ? (
                <div className="profile__genres">
                    <h3 className="k-eyebrow">Favourite genres</h3>
                    <ul className="chips">
                        {profile.favourite_genres.map((genre) => (
                            <li key={genre} className="k-chip">
                                {genre}
                            </li>
                        ))}
                    </ul>
                </div>
            ) : null}
        </section>
    );
}
