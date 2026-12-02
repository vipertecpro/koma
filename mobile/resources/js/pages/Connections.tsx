import { Head, Link, router } from '@inertiajs/react';
import { Avatar, Button, EmptyState, Icon } from '@koma/ui';
import { useState } from 'react';

import AppShell from '../components/AppShell';
import VerifiedBadge from '../components/VerifiedBadge';
import type { PersonSummary } from '../types';

export default function Connections({
    handle,
    direction,
    people,
    next,
}: {
    handle: string;
    direction: 'followers' | 'following';
    people: PersonSummary[];
    next: string | null;
}) {
    const [loading, setLoading] = useState(false);
    const heading = direction === 'followers' ? `People following @${handle}` : `People @${handle} follows`;

    // The server merges each page into `people`, so the list grows. The URL stays the same, so a
    // refresh starts again from the newest.
    function older() {
        if (!next) {
            return;
        }

        router.reload({
            data: { before: next },
            only: ['people', 'next'],
            preserveUrl: true,
            onStart: () => setLoading(true),
            onFinish: () => setLoading(false),
        });
    }

    return (
        <AppShell title={direction === 'followers' ? 'Followers' : 'Following'} back={`/@${handle}`}>
            <Head title={heading} />

            <p className="k-eyebrow">{heading}</p>

            {people.length ? (
                <ul className="list">
                    {people.map((person) => (
                        <li key={person.id}>
                            <Link href={`/@${person.handle}`} className="list__row person">
                                <Avatar src={person.avatar_url} name={person.name} size={44} />
                                <span className="list__text">
                                    <span className="list__title person__name">
                                        <span className="person__label">{person.name}</span>
                                        {person.verified ? <VerifiedBadge /> : null}
                                    </span>
                                    <span className="list__meta">
                                        @{person.handle}
                                        {person.bio ? ` · ${person.bio}` : ''}
                                    </span>
                                </span>
                                <Icon name="chevronRight" size={16} className="list__chevron" />
                            </Link>
                        </li>
                    ))}
                </ul>
            ) : (
                <EmptyState title="Nobody yet">
                    {direction === 'followers'
                        ? `When fans follow @${handle}, they show up here.`
                        : `When @${handle} follows fans, they show up here.`}
                </EmptyState>
            )}

            {next ? (
                <Button onClick={older} disabled={loading} className="k-button--block">
                    {loading ? 'Loading…' : 'Older'}
                </Button>
            ) : null}
        </AppShell>
    );
}
