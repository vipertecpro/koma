import { Head, Link } from '@inertiajs/react';
import { Icon, REPORT_REASONS } from '@koma/ui';

import DeskLayout, { DeskEmpty } from '@/layouts/DeskLayout';
import type { QueuedReport } from '@/types';

const KIND = { post: 'Post', comment: 'Comment', user: 'Profile' } as const;

function reasonLabel(key: string): string {
    return REPORT_REASONS.find((reason) => reason.key === key)?.label ?? key;
}

/**
 * The Proof desk: open reports grouped by what they're about. Urgent reasons come first
 * (sexualising a minor, self-harm, violence), then whatever most fans reported, then whatever has
 * waited longest. Nothing here names a reporter.
 */
export default function Index({ queue, waiting, limit }: { queue: QueuedReport[]; waiting: number; limit: number }) {
    return (
        <DeskLayout
            title="Proof desk"
            description="Open reports, grouped by what they're about. Urgent ones first, then the most reported, then the longest waiting."
        >
            <Head title="Proof desk · The Desk" />

            {queue.length === 0 ? (
                <DeskEmpty title="Nothing to look at">
                    When fans report a post, a comment or a profile, it waits here.
                </DeskEmpty>
            ) : (
                <div className="grid max-w-[860px] gap-3">
                    <p className="m-0 text-sm text-muted">
                        <span className="k-num">{waiting}</span> {waiting === 1 ? 'thing waits' : 'things wait'}
                        {waiting > limit ? `; the first ${limit} are shown` : ''}.
                    </p>
                    <ol className="m-0 grid list-none gap-3 p-0">
                        {queue.map((item) => (
                            <li key={`${item.target_type}-${item.target_id}`}>
                                <Item item={item} />
                            </li>
                        ))}
                    </ol>
                </div>
            )}
        </DeskLayout>
    );
}

function Item({ item }: { item: QueuedReport }) {
    return (
        <article className="k-card overflow-hidden" aria-label={`${KIND[item.target_type]} by @${item.handle}`}>
            <div className="grid gap-2 p-4">
                <header className="flex flex-wrap items-center gap-2 text-sm">
                    {item.urgent ? (
                        <span className="k-chip k-chip--danger">
                            <Icon name="flag" size={13} />
                            Urgent
                        </span>
                    ) : null}
                    <span className="k-chip">{KIND[item.target_type]}</span>
                    <Link href={`/desk/people/${item.target_user_id}`} className="font-semibold text-fg no-underline">
                        {item.name}
                    </Link>
                    <span className="text-muted">@{item.handle}</span>
                    <span className="ml-auto text-xs text-muted">
                        <span className="k-num">{item.reports}</span> {item.reports === 1 ? 'report' : 'reports'} ·
                        since{' '}
                        <time dateTime={item.first_reported}>
                            {new Date(item.first_reported).toLocaleString(undefined, {
                                dateStyle: 'medium',
                                timeStyle: 'short',
                            })}
                        </time>
                    </span>
                </header>
                {item.excerpt ? (
                    <p className="m-0 line-clamp-4 text-sm break-words whitespace-pre-line text-fg" dir="auto">
                        {item.excerpt}
                    </p>
                ) : (
                    <p className="m-0 text-sm text-muted">Pictures only.</p>
                )}
                <div className="flex flex-wrap gap-1.5">
                    {item.reasons.map((reason) => (
                        <span key={reason} className="k-chip k-chip--warn">
                            {reasonLabel(reason)}
                        </span>
                    ))}
                </div>
            </div>
            <div className="flex flex-wrap items-center gap-2 border-t border-line bg-surface-2 px-4 py-3 text-sm">
                {item.gone ? (
                    <span className="text-muted">
                        Deleted by its author since it was reported. The text above is what was reported.
                    </span>
                ) : item.link ? (
                    <Link href={item.link} className="text-muted no-underline hover:text-fg">
                        Open it in place
                    </Link>
                ) : null}
            </div>
        </article>
    );
}
