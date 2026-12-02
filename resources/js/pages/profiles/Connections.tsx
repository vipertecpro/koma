import { Head, Link } from '@inertiajs/react';
import { Avatar, buttonClass } from '@koma/ui';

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

    return (
        <SiteLayout>
            <Head title={title} />
            <div className="mx-auto max-w-2xl px-[max(16px,env(safe-area-inset-left))] py-8">
                <Link href={`/@${profile.handle}`} className="text-sm">
                    ← {profile.name}
                </Link>
                <h1 className="mt-2 mb-6 font-display text-3xl">{title}</h1>
                {people.length === 0 ? <p className="font-hand text-xl text-pencil">Nobody yet.</p> : null}
                <ul className="grid gap-2">
                    {people.map((person) => (
                        <li key={person.id}>
                            <Link
                                href={`/@${person.handle}`}
                                className="k-panel flex items-center gap-3 p-3 no-underline"
                            >
                                <Avatar src={person.avatar_url} name={person.name} size={44} />
                                <span className="min-w-0">
                                    <b className="flex items-center gap-1 text-text">
                                        {person.name} {person.verified ? <VerifiedBadge /> : null}
                                    </b>
                                    <span className="block truncate text-sm text-pencil">
                                        @{person.handle}
                                        {person.bio ? ` · ${person.bio}` : ''}
                                    </span>
                                </span>
                            </Link>
                        </li>
                    ))}
                </ul>
                {next ? (
                    <Link
                        href={`?before=${encodeURIComponent(next)}`}
                        className={buttonClass('default', 'mt-6')}
                        preserveScroll
                    >
                        Older
                    </Link>
                ) : null}
            </div>
        </SiteLayout>
    );
}
