import { Head, Link, router } from '@inertiajs/react';
import { Avatar, Button } from '@koma/ui';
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
            <Head title={direction === 'followers' ? `People following @${handle}` : `People @${handle} follows`} />

            <p className="list-intro">
                {direction === 'followers' ? `People following @${handle}` : `People @${handle} follows`}
            </p>

            {people.length === 0 ? <p className="k-hand empty">Nobody yet.</p> : null}

            <ul className="people">
                {people.map((person) => (
                    <li key={person.id}>
                        <Link href={`/@${person.handle}`} className="person k-panel">
                            <Avatar src={person.avatar_url} name={person.name} size={44} />
                            <span className="person__text">
                                <b className="person__name">
                                    {person.name}
                                    {person.verified ? <VerifiedBadge /> : null}
                                </b>
                                <span className="person__line">
                                    @{person.handle}
                                    {person.bio ? ` · ${person.bio}` : ''}
                                </span>
                            </span>
                        </Link>
                    </li>
                ))}
            </ul>

            {next ? (
                <Button onClick={older} disabled={loading} className="older">
                    {loading ? 'Loading…' : 'Older'}
                </Button>
            ) : null}
        </AppShell>
    );
}
