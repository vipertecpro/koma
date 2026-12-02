import { Head, Link, router } from '@inertiajs/react';
import { Avatar, Balloon, Button, FocusLines, Panel } from '@koma/ui';

import VerifiedBadge from '@/components/VerifiedBadge';
import AppLayout from '@/layouts/AppLayout';
import type { PersonSummary, Profile } from '@/types';

/** Home until posts arrive in milestone 3: a welcome panel and people worth following. */
export default function Home({ me, suggestions }: { me: Profile; suggestions: PersonSummary[] }) {
    return (
        <AppLayout>
            <Head title="Home" />
            <Panel className="relative grid min-h-44 place-items-center overflow-hidden p-6 text-center">
                <FocusLines />
                <Balloon className="relative z-[1]">Okaeri, {me.name.split(' ')[0]}!</Balloon>
            </Panel>
            <p className="mt-4 text-pencil">
                Your feed arrives with posts in milestone 3. Until then, follow a few fans so it isn't empty on day one.
            </p>

            <h2 className="mt-10 mb-4 font-display text-2xl">People to follow</h2>
            <ul className="grid gap-3 sm:grid-cols-2">
                {suggestions.map((person) => (
                    <li key={person.id} className="k-panel flex items-center gap-3 p-3">
                        <Link
                            href={`/@${person.handle}`}
                            className="flex min-w-0 flex-1 items-center gap-3 no-underline"
                        >
                            <Avatar src={person.avatar_url} name={person.name} size={44} />
                            <span className="min-w-0">
                                <b className="flex items-center gap-1 text-text">
                                    <span className="truncate">{person.name}</span>
                                    {person.verified ? <VerifiedBadge /> : null}
                                </b>
                                <span className="block truncate text-sm text-pencil">@{person.handle}</span>
                            </span>
                        </Link>
                        <Button onClick={() => router.post(`/@${person.handle}/follow`, {}, { preserveScroll: true })}>
                            Follow
                        </Button>
                    </li>
                ))}
            </ul>
        </AppLayout>
    );
}
