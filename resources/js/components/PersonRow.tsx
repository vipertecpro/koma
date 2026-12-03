import { Link } from '@inertiajs/react';
import { Avatar } from '@koma/ui';
import type { ReactNode } from 'react';

import VerifiedBadge from '@/components/VerifiedBadge';
import type { PersonSummary } from '@/types';

/**
 * One person in a list: avatar, name, handle and a line under it, with room for an action.
 *
 * The note sits outside the profile link so it can hold links of its own (a series, a club)
 * without nesting one anchor in another. `compact` drops the handle and lets the note wrap to two
 * lines, for narrow side columns.
 */
export default function PersonRow({
    person,
    note,
    action,
    compact = false,
}: {
    person: PersonSummary;
    note?: ReactNode;
    action?: ReactNode;
    compact?: boolean;
}) {
    const href = `/@${person.handle}`;

    return (
        <div className="flex items-center gap-3 px-4 py-3 sm:px-5">
            <Link href={href} tabIndex={-1} aria-hidden="true" className="shrink-0">
                <Avatar src={person.avatar_url} name={person.name} size={40} />
            </Link>
            <div className="min-w-0 flex-1">
                <Link href={href} className="group flex min-w-0 items-center gap-1.5 no-underline">
                    <span className="truncate text-sm font-medium text-fg group-hover:text-accent">{person.name}</span>
                    {person.verified ? <VerifiedBadge size={14} /> : null}
                    {compact ? null : <span className="truncate text-sm text-subtle">@{person.handle}</span>}
                </Link>
                {note ? (
                    <p className={`m-0 mt-0.5 text-sm text-muted ${compact ? 'line-clamp-2' : 'truncate'}`}>{note}</p>
                ) : null}
            </div>
            {action}
        </div>
    );
}
