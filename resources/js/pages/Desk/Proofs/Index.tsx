import { Head, Link, router } from '@inertiajs/react';
import { Icon, REPORT_REASONS } from '@koma/ui';
import { useRef } from 'react';

import { KeyHelp, focusInView, useShortcuts } from '@/components/Shortcuts';
import DeskLayout, { DeskEmpty } from '@/layouts/DeskLayout';
import type { QueuedReport } from '@/types';

const KIND = { post: 'Post', comment: 'Comment', user: 'Profile', message: 'Message' } as const;

export function reasonLabel(key: string): string {
    return REPORT_REASONS.find((reason) => reason.key === key)?.label ?? key;
}

export function caseHref(item: { target_type: string; target_id: number }): string {
    return `/desk/proofs/${item.target_type}/${item.target_id}`;
}

/**
 * The Proof desk: open reports grouped by what they're about. Urgent reasons come first
 * (sexualising a minor, self-harm, violence), then whatever Koma's rules hold (its author is
 * waiting), then whatever most fans reported, then whatever has waited longest. Nothing here
 * names a reporter.
 *
 * Keyboard: j and k (or the arrows, once a case has focus) move between cases, Enter or o opens
 * the one with focus.
 */
export default function Index({ queue, waiting, limit }: { queue: QueuedReport[]; waiting: number; limit: number }) {
    const list = useRef<HTMLOListElement>(null);

    function move(step: number) {
        const links = Array.from(list.current?.querySelectorAll<HTMLAnchorElement>('.k-case__open') ?? []);
        const at = links.indexOf(document.activeElement as HTMLAnchorElement);
        focusInView(links[at === -1 ? 0 : Math.min(Math.max(at + step, 0), links.length - 1)]);
    }
    const onCase = () => document.activeElement?.classList.contains('k-case__open') ?? false;

    useShortcuts({
        j: () => move(1),
        k: () => move(-1),
        ArrowDown: () => onCase() && (move(1), true),
        ArrowUp: () => onCase() && (move(-1), true),
        o: () => {
            const active = document.activeElement;
            if (active instanceof HTMLAnchorElement && active.classList.contains('k-case__open')) {
                router.visit(active.href);
            }
        },
    });

    return (
        <DeskLayout
            title="Proof desk"
            description="Open reports, grouped by what they're about. Urgent ones first, then what Koma's rules hold, then the most reported, then the longest waiting."
        >
            <Head title="Proof desk · The Desk" />

            {queue.length === 0 ? (
                <DeskEmpty title="Nothing to look at">
                    When fans report a post, a comment or a profile, it waits here.
                </DeskEmpty>
            ) : (
                <div className="grid max-w-[860px] gap-3">
                    <div className="flex flex-wrap items-baseline justify-between gap-2">
                        <p className="m-0 text-sm text-muted">
                            <span className="k-num">{waiting}</span> {waiting === 1 ? 'thing waits' : 'things wait'}
                            {waiting > limit ? `; the first ${limit} are shown` : ''}.
                        </p>
                        <KeyHelp
                            keys={[
                                ['j', 'Next case'],
                                ['k', 'Previous case'],
                                ['Enter', 'Open the case'],
                                ['?', 'Show or hide these keys'],
                            ]}
                        />
                    </div>
                    <ol ref={list} className="m-0 grid list-none gap-3 p-0">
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
        <article className="k-card k-case overflow-hidden" aria-label={`${KIND[item.target_type]} by @${item.handle}`}>
            <div className="grid gap-2 p-4">
                <header className="flex flex-wrap items-center gap-2 text-sm">
                    {item.urgent ? (
                        <span className="k-chip k-chip--danger">
                            <Icon name="flag" size={13} />
                            Urgent
                        </span>
                    ) : null}
                    {item.held ? (
                        <span className="k-chip k-chip--warn">
                            <Icon name="filter" size={13} />
                            Held by a rule
                        </span>
                    ) : null}
                    <span className="k-chip">{KIND[item.target_type]}</span>
                    <Link href={caseHref(item)} className="k-case__open">
                        {item.name}
                    </Link>
                    <span className="text-muted">@{item.handle}</span>
                    {item.decidable ? null : <span className="k-chip">Above your rank</span>}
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
            <div className="flex flex-wrap items-center gap-x-4 gap-y-2 border-t border-line bg-surface-2 px-4 py-3 text-sm">
                <Link href={caseHref(item)} className="font-medium text-fg no-underline" tabIndex={-1}>
                    {item.decidable ? 'Decide' : 'Read the case'}
                </Link>
                {item.gone ? (
                    <span className="text-muted">
                        Deleted by its author since it was reported. The text above is what was reported.
                    </span>
                ) : item.held ? (
                    <span className="text-muted">Only its author sees it until you decide.</span>
                ) : item.link ? (
                    <Link href={item.link} className="text-muted no-underline hover:text-fg">
                        Open it in place
                    </Link>
                ) : null}
            </div>
        </article>
    );
}
