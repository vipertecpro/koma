import { router } from '@inertiajs/react';
import { Button, Card, Disclosure, Icon, ReportSheet } from '@koma/ui';
import { useState } from 'react';

import { sendReport } from '@/components/Report';

import type { Relation } from '@/types';

// No text colour here: each item sets its own, so Block can be the one in red.
const item =
    'flex h-9 w-full items-center gap-2.5 rounded-sm px-2.5 text-left text-sm font-medium hover:bg-surface-2 focus-visible:bg-surface-2';

/**
 * The "more" button on someone else's profile: mute, block and report. Mute and block take
 * effect at once and say so in the flash message; nothing here tells the other fan.
 */
export function ProfileSafetyMenu({ id, handle, relation }: { id: number; handle: string; relation: Relation }) {
    const [reporting, setReporting] = useState(false);
    const send = (method: 'post' | 'delete', what: 'mute' | 'block') =>
        router[method](`/@${handle}/${what}`, {}, { preserveScroll: true });

    return (
        <>
            <Disclosure
                label={`More for @${handle}`}
                trigger={<Icon name="more" size={18} />}
                triggerClassName="k-button k-button--ghost k-button--icon"
                panelClassName="right-0 left-auto grid w-56 gap-0.5 p-1.5"
            >
                <button
                    type="button"
                    className={`${item} text-fg`}
                    onClick={() => send(relation.muting ? 'delete' : 'post', 'mute')}
                >
                    <Icon name="mute" size={16} />
                    {relation.muting ? `Unmute @${handle}` : `Mute @${handle}`}
                </button>
                <button
                    type="button"
                    className={`${item} ${relation.blocking ? 'text-fg' : 'text-danger'}`}
                    onClick={() => send(relation.blocking ? 'delete' : 'post', 'block')}
                >
                    <Icon name="block" size={16} />
                    {relation.blocking ? `Unblock @${handle}` : `Block @${handle}`}
                </button>
                <button type="button" className={`${item} text-danger`} onClick={() => setReporting(true)}>
                    <Icon name="flag" size={16} />
                    {`Report @${handle}`}
                </button>
            </Disclosure>
            <ReportSheet
                open={reporting}
                onClose={() => setReporting(false)}
                target={{ type: 'user', id, label: `@${handle}` }}
                send={sendReport}
            />
        </>
    );
}

/** What someone you blocked looks like: who they are, what the block means, and the way back. */
export function BlockedNotice({ handle, name }: { handle: string; name: string }) {
    return (
        <Card className="max-w-[760px]">
            <div className="grid justify-items-start gap-3">
                <p className="m-0 flex items-center gap-2 font-semibold">
                    <Icon name="block" size={18} />
                    You blocked @{handle}
                </p>
                <p className="m-0 text-sm text-muted">
                    {name.split(' ')[0]} can't see your profile, posts or comments, follow you, reply to you or mention
                    you, and you won't see theirs. They aren't told.
                </p>
                <Button
                    variant="secondary"
                    size="sm"
                    onClick={() => router.delete(`/@${handle}/block`, { preserveScroll: true })}
                >
                    Unblock
                </Button>
            </div>
        </Card>
    );
}

/** A quiet line above a muted fan's posts, when you open their profile anyway. */
export function MutedNotice({ handle }: { handle: string }) {
    return (
        <p className="m-0 flex flex-wrap items-center gap-2 text-sm text-muted">
            <Icon name="mute" size={15} />
            You muted @{handle}. Their posts stay out of your feeds and threads.
            <button
                type="button"
                className="k-link text-sm"
                onClick={() => router.delete(`/@${handle}/mute`, { preserveScroll: true })}
            >
                Unmute
            </button>
        </p>
    );
}
