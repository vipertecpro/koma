import { Link } from '@inertiajs/react';
import { Icon, formatCount } from '@koma/ui';

import type { ClubCard } from '@/types/community';

/** A club in a grid: its name, what it's about, how many are in it, and whether it's private. */
export default function ClubTile({ club }: { club: ClubCard }) {
    return (
        <Link
            href={`/clubs/${club.slug}`}
            className="k-card group grid content-start gap-2 p-4 no-underline transition-colors hover:border-line-strong"
        >
            <span className="flex items-center gap-2">
                <span className="truncate font-semibold text-fg group-hover:text-accent">{club.name}</span>
                {club.private ? (
                    <span className="k-chip shrink-0" title="Private club">
                        <Icon name="lock" size={12} />
                        Private
                    </span>
                ) : null}
            </span>
            {club.description ? <span className="line-clamp-2 text-sm text-muted">{club.description}</span> : null}
            <span className="mt-auto flex items-center gap-2 text-xs text-subtle">
                <Icon name="users" size={13} />
                <span className="k-num">{formatCount(club.members_count)}</span>
                {club.members_count === 1 ? 'member' : 'members'}
                {club.series_title ? (
                    <>
                        <span aria-hidden="true">·</span>
                        <span className="truncate">{club.series_title}</span>
                    </>
                ) : null}
            </span>
        </Link>
    );
}
