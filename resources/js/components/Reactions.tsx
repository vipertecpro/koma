import { router, usePage } from '@inertiajs/react';
import { Icon, REACTIONS, Reaction } from '@koma/ui';
import type { ReactionKind } from '@koma/ui';
import { useId, useRef, useState } from 'react';

import { send, sendFailure } from '@/lib/send';
import type { ReactionTally, SharedProps } from '@/types';

interface Reactions {
    mine: ReactionKind | null;
    counts: ReactionTally[];
}

const KINDS = Object.keys(REACTIONS) as ReactionKind[];

/**
 * A post's or comment's reactions: the ones people chose, each a toggle, and a button that opens
 * all six. The change shows at once and the server's exact counts replace it; if the write fails
 * the bar goes back to how it was and says why. Guests see the counts and are sent to sign in.
 */
export function ReactionBar({
    url,
    counts,
    mine,
    readOnly = false,
}: {
    url: string;
    counts: ReactionTally[];
    mine: ReactionKind | null;
    readOnly?: boolean;
}) {
    const signedIn = Boolean(usePage<SharedProps>().props.auth.user);
    const [state, setState] = useState<Reactions>({ mine, counts });
    const [open, setOpen] = useState(false);
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState<string | null>(null);
    const toggle = useRef<HTMLButtonElement>(null);
    const picker = useId();

    async function choose(kind: ReactionKind | null) {
        if (!signedIn) {
            router.visit('/login');
            return;
        }
        if (busy) return;

        const before = state;
        setState(guess(state, kind));
        setOpen(false);
        setBusy(true);
        setError(null);
        try {
            setState(kind ? await send<Reactions>('post', url, { kind }) : await send<Reactions>('delete', url));
        } catch (failure) {
            setState(before);
            setError(sendFailure(failure));
        } finally {
            setBusy(false);
        }
    }

    if (readOnly && state.counts.length === 0) return null;

    return (
        <div className="k-reactions">
            {state.counts.map((tally) => (
                <Reaction
                    key={tally.kind}
                    kind={tally.kind}
                    count={tally.count}
                    pressed={state.mine === tally.kind}
                    onToggle={readOnly ? undefined : (pressed) => choose(pressed ? tally.kind : null)}
                />
            ))}
            {readOnly ? null : (
                <button
                    ref={toggle}
                    type="button"
                    className="k-reactions__add"
                    aria-expanded={open}
                    aria-controls={picker}
                    aria-label={state.mine ? 'Change your reaction' : 'React'}
                    title="React"
                    onClick={() => setOpen(!open)}
                >
                    <Icon name={open ? 'x' : 'plus'} size={14} />
                </button>
            )}
            {open ? (
                <div
                    id={picker}
                    className="k-reactions__picker"
                    role="group"
                    aria-label="Reactions"
                    onKeyDown={(event) => {
                        if (event.key === 'Escape') {
                            setOpen(false);
                            toggle.current?.focus();
                        }
                    }}
                >
                    {KINDS.map((kind, index) => (
                        <button
                            key={kind}
                            type="button"
                            className="k-reactions__choice"
                            aria-pressed={state.mine === kind}
                            aria-label={`${REACTIONS[kind].meaning} (${REACTIONS[kind].romaji})`}
                            title={`${REACTIONS[kind].romaji}: ${REACTIONS[kind].meaning}`}
                            autoFocus={index === 0}
                            onClick={() => choose(state.mine === kind ? null : kind)}
                        >
                            <span lang="ja">{REACTIONS[kind].kana}</span>
                        </button>
                    ))}
                </div>
            ) : null}
            {error ? (
                <p className="k-reactions__error" role="status">
                    {error}
                </p>
            ) : null}
        </div>
    );
}

/** What the counts will be once the server agrees: shown at once, then replaced. */
function guess({ mine, counts }: Reactions, kind: ReactionKind | null): Reactions {
    const next = counts.map((tally) => ({ ...tally, count: tally.count - (tally.kind === mine ? 1 : 0) }));
    if (kind) {
        const existing = next.find((tally) => tally.kind === kind);
        if (existing) existing.count += 1;
        else next.push({ kind, count: 1 });
    }

    return { mine: kind, counts: next.filter((tally) => tally.count > 0) };
}

/** Saves a post for later, privately. Guests are sent to sign in. */
export function SaveButton({ postId, saved }: { postId: number; saved: boolean }) {
    const signedIn = Boolean(usePage<SharedProps>().props.auth.user);
    const [on, setOn] = useState(saved);
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState<string | null>(null);

    async function toggle() {
        if (!signedIn) {
            router.visit('/login');
            return;
        }
        if (busy) return;

        setOn(!on);
        setBusy(true);
        setError(null);
        try {
            await send(on ? 'delete' : 'post', `/p/${postId}/save`);
        } catch (failure) {
            setOn(on);
            setError(sendFailure(failure));
        } finally {
            setBusy(false);
        }
    }

    return (
        <>
            <button
                type="button"
                className="k-post__count k-post__save"
                aria-pressed={on}
                aria-label={on ? 'Saved' : 'Save'}
                title={on ? 'Saved: only you can see this' : 'Save for later'}
                onClick={toggle}
            >
                <Icon name="bookmark" size={15} />
            </button>
            {error ? (
                <span className="k-reactions__error" role="status">
                    {error}
                </span>
            ) : null}
        </>
    );
}
