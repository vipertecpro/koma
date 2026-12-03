import { Link } from '@inertiajs/react';
import { Avatar, formatCount } from '@koma/ui';

import VerifiedBadge from '@/components/VerifiedBadge';
import { PAGE_KINDS } from '@/types/community';
import type { PageCard } from '@/types/community';

export function kindLabel(kind: PageCard['kind']): string {
    return PAGE_KINDS.find((option) => option.value === kind)?.label ?? kind;
}

/** A page in a grid: its name, badge, kind and followers. */
export default function PageTile({ page }: { page: PageCard }) {
    return (
        <Link
            href={`/pages/${page.slug}`}
            className="k-card group grid grid-cols-[auto_minmax(0,1fr)] content-start items-center gap-x-3 gap-y-2 p-4 no-underline transition-colors hover:border-line-strong"
        >
            <Avatar src={null} name={page.name} size={40} />
            <span className="grid min-w-0">
                <span className="flex min-w-0 items-center gap-1.5">
                    <span className="truncate font-semibold text-fg group-hover:text-accent">{page.name}</span>
                    {page.verified ? <VerifiedBadge size={14} /> : null}
                </span>
                <span className="text-xs text-subtle">
                    {kindLabel(page.kind)} · <span className="k-num">{formatCount(page.followers_count)}</span>{' '}
                    {page.followers_count === 1 ? 'follower' : 'followers'}
                </span>
            </span>
            {page.about ? <span className="col-span-2 line-clamp-2 text-sm text-muted">{page.about}</span> : null}
        </Link>
    );
}
