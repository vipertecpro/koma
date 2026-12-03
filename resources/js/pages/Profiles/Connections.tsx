import { Head, Link } from '@inertiajs/react';
import { Avatar, Card, EmptyState, Icon, buttonClass, formatCount } from '@koma/ui';

import VerifiedBadge from '@/components/VerifiedBadge';
import SiteLayout from '@/layouts/SiteLayout';
import type { PersonSummary, Profile } from '@/types';

export default function Connections({
    profile,
    direction,
    people,
    next,
}: {
    profile: Profile;
    direction: 'followers' | 'following';
    people: PersonSummary[];
    next: string | null;
}) {
    const title =
        direction === 'followers' ? `People following @${profile.handle}` : `People @${profile.handle} follows`;
    const tabs = [
        { key: 'followers', label: 'Followers', count: profile.followers_count },
        { key: 'following', label: 'Following', count: profile.following_count },
    ] as const;

    return (
        <SiteLayout>
            <Head title={title} />
            <div className="k-page max-w-[720px] pt-8 sm:pt-12">
                <Link
                    href={`/@${profile.handle}`}
                    className="group inline-flex items-center gap-3 rounded-md no-underline"
                    aria-label={`Back to ${profile.name}'s profile`}
                >
                    <Avatar src={profile.avatar_url} name={profile.name} size={40} />
                    <span className="min-w-0">
                        <span className="flex items-center gap-1.5 text-base font-semibold tracking-tight text-fg group-hover:text-accent">
                            <span className="truncate">{profile.name}</span>
                            {profile.verified ? <VerifiedBadge size={15} /> : null}
                        </span>
                        <span className="block text-sm text-muted">@{profile.handle}</span>
                    </span>
                </Link>
                <h1 className="sr-only">{title}</h1>

                <nav className="k-tabs mt-6" aria-label="Connections">
                    {tabs.map((tab) => (
                        <Link
                            key={tab.key}
                            href={`/@${profile.handle}/${tab.key}`}
                            className="k-tab inline-flex items-center gap-2 no-underline"
                            aria-current={direction === tab.key ? 'page' : undefined}
                        >
                            {tab.label}
                            <span className="k-num text-xs text-subtle">{formatCount(tab.count)}</span>
                        </Link>
                    ))}
                </nav>

                <div className="mt-6">
                    {people.length === 0 ? (
                        <EmptyState title="Nobody yet">
                            {direction === 'followers'
                                ? `No one follows @${profile.handle} yet.`
                                : `@${profile.handle} isn't following anyone yet.`}
                        </EmptyState>
                    ) : (
                        <Card padded={false} className="overflow-hidden">
                            <ul className="m-0 list-none divide-y divide-line p-0" aria-label={title}>
                                {people.map((person) => (
                                    <li key={person.id}>
                                        <Link
                                            href={`/@${person.handle}`}
                                            className="group flex items-center gap-3 px-4 py-3 no-underline transition-colors hover:bg-surface-2 focus-visible:bg-surface-2 sm:px-5"
                                        >
                                            <Avatar src={person.avatar_url} name={person.name} size={40} />
                                            <span className="min-w-0 flex-1">
                                                <span className="flex min-w-0 items-center gap-1.5">
                                                    <span className="truncate text-sm font-medium text-fg">
                                                        {person.name}
                                                    </span>
                                                    {person.verified ? <VerifiedBadge size={14} /> : null}
                                                    <span className="truncate text-sm text-subtle">
                                                        @{person.handle}
                                                    </span>
                                                </span>
                                                {person.bio ? (
                                                    <span className="mt-0.5 block truncate text-sm text-muted">
                                                        {person.bio}
                                                    </span>
                                                ) : null}
                                            </span>
                                            <Icon
                                                name="chevronRight"
                                                size={16}
                                                className="text-subtle transition-transform group-hover:translate-x-0.5"
                                            />
                                        </Link>
                                    </li>
                                ))}
                            </ul>
                        </Card>
                    )}
                </div>

                {next ? (
                    <div className="mt-6 flex justify-center">
                        <Link
                            href={`?before=${encodeURIComponent(next)}`}
                            className={buttonClass('secondary')}
                            preserveScroll
                        >
                            Older
                        </Link>
                    </div>
                ) : null}
            </div>
        </SiteLayout>
    );
}
