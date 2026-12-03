import { Head, Link, router } from '@inertiajs/react';
import { Avatar, Button, EmptyState } from '@koma/ui';

import SettingsLayout, { SettingsBody, SettingsSection } from '@/layouts/SettingsLayout';
import type { ListedPerson } from '@/types';

/**
 * Settings → Safety: everyone you've blocked or muted. Blocking works both ways and ends any
 * follow between you; muting only quiets them for you. Neither tells the other person.
 */
export default function Safety({
    blocked,
    muted,
    limit,
}: {
    blocked: ListedPerson[];
    muted: ListedPerson[];
    limit: number;
}) {
    return (
        <SettingsLayout>
            <Head title="Safety settings" />

            <SettingsSection
                title="Blocked"
                description="They can't see your profile, posts or comments, follow you, reply to you or mention you, and you won't see theirs."
            >
                <PeopleList
                    people={blocked}
                    limit={limit}
                    action="Unblock"
                    path="block"
                    empty="You haven't blocked anyone. Block someone from the menu on their profile."
                />
            </SettingsSection>

            <SettingsSection
                title="Muted"
                description="Their posts and comments stay out of your feeds and threads. Their profile still opens if you go looking, and they aren't told."
            >
                <PeopleList
                    people={muted}
                    limit={limit}
                    action="Unmute"
                    path="mute"
                    empty="You haven't muted anyone. Mute someone from the menu on their profile."
                />
            </SettingsSection>
        </SettingsLayout>
    );
}

function PeopleList({
    people,
    limit,
    action,
    path,
    empty,
}: {
    people: ListedPerson[];
    limit: number;
    action: string;
    path: 'block' | 'mute';
    empty: string;
}) {
    if (people.length === 0) {
        return (
            <SettingsBody>
                <EmptyState title="Nobody here">{empty}</EmptyState>
            </SettingsBody>
        );
    }

    return (
        <SettingsBody className="gap-0 pt-2 sm:pt-3">
            <ul className="m-0 grid list-none divide-y divide-line p-0">
                {people.map((person) => (
                    <li key={person.id} className="flex items-center gap-3 py-3">
                        <Avatar src={person.avatar_url} name={person.name} size={36} />
                        <div className="grid min-w-0 flex-1">
                            <span className="truncate text-sm font-semibold">{person.name}</span>
                            <span className="truncate text-xs text-muted">
                                <Link href={`/@${person.handle}`} className="text-muted no-underline hover:text-fg">
                                    @{person.handle}
                                </Link>{' '}
                                · since {person.since}
                            </span>
                        </div>
                        <Button
                            variant="secondary"
                            size="sm"
                            aria-label={`${action} @${person.handle}`}
                            onClick={() => router.delete(`/@${person.handle}/${path}`, { preserveScroll: true })}
                        >
                            {action}
                        </Button>
                    </li>
                ))}
            </ul>
            {people.length >= limit ? (
                <p className="m-0 pt-3 text-xs text-subtle">Showing the {limit} most recent.</p>
            ) : null}
        </SettingsBody>
    );
}
