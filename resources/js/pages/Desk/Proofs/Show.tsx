import { Head, Link, router, useForm } from '@inertiajs/react';
import { Button, Icon, TextArea, TextField } from '@koma/ui';
import type { FormEvent, KeyboardEvent } from 'react';

import { KeyHelp, useShortcuts } from '@/components/Shortcuts';
import DeskLayout from '@/layouts/DeskLayout';
import { reasonLabel } from '@/pages/Desk/Proofs/Index';
import type { Outcome, PastDecision, ProofCase } from '@/types';

const KIND = { post: 'Post', comment: 'Comment', user: 'Profile', message: 'Message' } as const;

/** Each outcome: its key, its name, and what it does, said plainly before anyone picks it. */
const OUTCOMES: {
    key: string;
    value: Outcome;
    label: string;
    hint: (kind: ProofCase['target_type'], held: boolean) => string;
}[] = [
    {
        key: 'd',
        value: 'dismissed',
        label: 'Dismiss',
        hint: (kind, held) =>
            held
                ? `Nothing wrong after all. The ${kind} goes up for everyone, and its author hears nothing more.`
                : 'No rule broken. The reports close; reporters hear "no rule broken" and the fan hears nothing.',
    },
    {
        key: 'r',
        value: 'removed',
        label: 'Remove',
        hint: (kind, held) =>
            held
                ? `Keeps the ${kind} down for good. Its author still sees it, with your reason.`
                : `Takes the ${kind} down. Its author still sees it, with your reason. Reporters hear it was removed.`,
    },
    {
        key: 'w',
        value: 'warned',
        label: 'Warn',
        hint: (kind, held) =>
            held
                ? `Puts the ${kind} up and tells the fan, with your reason.`
                : 'Leaves it up and tells the fan, with your reason. Reporters hear action was taken.',
    },
    {
        key: 's',
        value: 'suspended',
        label: 'Suspend',
        hint: (kind) =>
            `Signs the fan out everywhere for the days you set${kind === 'user' || kind === 'message' ? '' : `, and takes the ${kind} down`}.`,
    },
    {
        key: 'b',
        value: 'banned',
        label: 'Ban',
        hint: (kind) =>
            `Signs the fan out until staff lift it, and hides their posts${kind === 'user' || kind === 'message' ? '' : `, this ${kind} too`}.`,
    },
];

const VERB: Record<Outcome, string> = {
    dismissed: 'Dismissed',
    removed: 'Removed',
    warned: 'Warned',
    suspended: 'Suspended',
    banned: 'Banned',
};

function when(iso: string): string {
    return new Date(iso).toLocaleString(undefined, { dateStyle: 'medium', timeStyle: 'short' });
}

/**
 * One reported thing on the Proof desk: the text as it stands, every open report (never who sent
 * it), the fan's history, and the decision. Keys: d, r, w, s and b pick an outcome and move to
 * the reason; Ctrl or ⌘ with Enter decides; Escape leaves a field, then u or Escape goes back.
 */
export default function Show(props: { case: ProofCase; reason_limit: number }) {
    // A decision opens the next case on this same page. Keying on the case starts every case with
    // an empty form, so an outcome and reason picked for one can never carry over to the next.
    return <Case key={`${props.case.target_type}-${props.case.target_id}`} {...props} />;
}

function Case({ case: item, reason_limit }: { case: ProofCase; reason_limit: number }) {
    const form = useForm<{ outcome: Outcome | ''; reason: string; days: number }>({
        outcome: '',
        reason: '',
        days: 7,
    });
    const open = item.reports.length > 0;
    const deciding = open && item.decidable;
    const offered = OUTCOMES.filter(
        (outcome) =>
            (outcome.value !== 'removed' ||
                (item.target_type !== 'user' && item.target_type !== 'message' && !item.gone)) &&
            (item.can_moderate_people || (outcome.value !== 'suspended' && outcome.value !== 'banned')),
    );

    function pick(outcome: Outcome) {
        form.setData('outcome', outcome);
        form.clearErrors();
        document.getElementById('case-reason')?.focus();
    }

    function submit(event?: FormEvent) {
        event?.preventDefault();
        form.post(`/desk/proofs/${item.target_type}/${item.target_id}/decision`, { onSuccess: () => form.reset() });
    }

    function submitOnCommand(event: KeyboardEvent<HTMLTextAreaElement>) {
        if (event.key === 'Enter' && (event.metaKey || event.ctrlKey)) submit(event);
    }

    const back = () => router.visit('/desk/proofs');
    useShortcuts({
        u: back,
        Escape: back,
        ...(deciding ? Object.fromEntries(offered.map((outcome) => [outcome.key, () => pick(outcome.value)])) : {}),
    });

    const chosen = OUTCOMES.find((outcome) => outcome.value === form.data.outcome);

    return (
        <DeskLayout
            title={`${KIND[item.target_type]} by @${item.person.handle}`}
            description={
                open
                    ? `${item.reports.length} open ${item.reports.length === 1 ? 'report' : 'reports'}. Nothing here says who sent them.`
                    : 'Nothing about this is open.'
            }
        >
            <Head title={`${KIND[item.target_type]} by @${item.person.handle} · Proof desk`} />

            <div className="grid max-w-[860px] gap-4">
                <div className="flex flex-wrap items-center justify-between gap-2 text-sm">
                    <Link href="/desk/proofs" className="text-muted no-underline hover:text-fg">
                        ← Proof desk
                    </Link>
                    <KeyHelp
                        keys={[
                            ...(deciding
                                ? offered.map((outcome): [string, string] => [outcome.key, outcome.label])
                                : []),
                            ['Ctrl ↵', 'Decide (⌘ ↵ on a Mac)'],
                            ['u', 'Back to the queue'],
                            ['?', 'Show or hide these keys'],
                        ]}
                    />
                </div>

                <section className="k-card grid gap-3 p-4" aria-labelledby="case-person">
                    <header className="flex flex-wrap items-center gap-2 text-sm">
                        <span className="k-chip">{KIND[item.target_type]}</span>
                        <Link
                            id="case-person"
                            href={`/desk/people/${item.person.id}`}
                            className="font-semibold text-fg no-underline"
                        >
                            {item.person.name}
                        </Link>
                        <span className="text-muted">@{item.person.handle}</span>
                        {item.person.standing !== 'active' ? (
                            <span className="k-chip k-chip--danger">
                                {item.person.standing === 'banned' ? 'Banned' : 'Suspended'}
                            </span>
                        ) : null}
                        {item.held ? (
                            <span className="k-chip k-chip--warn">Held by a rule</span>
                        ) : item.removed ? (
                            <span className="k-chip k-chip--warn">Removed</span>
                        ) : null}
                        <span className="ml-auto text-xs text-muted">
                            <span className="k-num">{item.open_about_person}</span> open{' '}
                            {item.open_about_person === 1 ? 'report' : 'reports'} about their things
                        </span>
                    </header>

                    {item.gone ? (
                        <p className="m-0 text-sm text-muted">
                            {item.target_type === 'message'
                                ? 'Gone since it was reported: its conversation or its author’s account was deleted.'
                                : 'Deleted by its author since it was reported. The reports below keep what each reporter saw.'}
                        </p>
                    ) : item.target_type === 'message' ? (
                        <p className="m-0 text-sm text-muted">
                            A private message. Read it on its conversation’s page, where each read is logged, while a
                            report about it is open.
                        </p>
                    ) : item.content ? (
                        <p className="m-0 text-[15px] break-words whitespace-pre-line text-fg" dir="auto">
                            {item.content}
                        </p>
                    ) : (
                        <p className="m-0 text-sm text-muted">No text.</p>
                    )}

                    {item.pictures > 0 ? (
                        <div className="flex flex-wrap gap-2">
                            {Array.from({ length: item.pictures }, (_, position) => (
                                <a
                                    key={position}
                                    href={`/desk/posts/${item.target_id}/pictures/${position}`}
                                    target="_blank"
                                    rel="noreferrer"
                                >
                                    <img
                                        src={`/desk/posts/${item.target_id}/pictures/${position}`}
                                        alt={`Picture ${position + 1} of the post`}
                                        loading="lazy"
                                        className="size-24 rounded-[var(--k-r-sm)] border border-line object-cover"
                                    />
                                </a>
                            ))}
                        </div>
                    ) : null}

                    {/* A removed or held post or comment exists only for its author: the link would 404. */}
                    {item.link && !item.removed ? (
                        <Link href={item.link} className="justify-self-start text-sm text-muted hover:text-fg">
                            {item.target_type === 'message' ? 'Open the conversation' : 'Open it in place'}
                        </Link>
                    ) : null}
                </section>

                {open ? (
                    <section className="grid gap-2" aria-labelledby="case-reports">
                        <h2 id="case-reports" className="m-0 text-sm font-semibold">
                            Reports
                        </h2>
                        <ol className="m-0 grid list-none gap-2 p-0">
                            {item.reports.map((report) => (
                                <li key={report.id} className="k-card grid gap-1.5 p-3 text-sm">
                                    <div className="flex flex-wrap items-center gap-2">
                                        <span className="k-chip k-chip--warn">{reasonLabel(report.reason)}</span>
                                        {report.held ? <span className="k-chip">From Koma's rules</span> : null}
                                        <time className="ml-auto text-xs text-muted" dateTime={report.filed}>
                                            {when(report.filed)}
                                        </time>
                                    </div>
                                    {report.note && report.held ? (
                                        <p className="m-0 break-words text-fg" dir="auto">
                                            {report.note}
                                        </p>
                                    ) : report.note ? (
                                        <p className="m-0 break-words text-fg" dir="auto">
                                            &ldquo;{report.note}&rdquo;
                                        </p>
                                    ) : null}
                                    {report.excerpt && report.excerpt !== item.content ? (
                                        <p className="m-0 line-clamp-3 text-xs break-words text-muted" dir="auto">
                                            They saw: {report.excerpt}
                                        </p>
                                    ) : null}
                                </li>
                            ))}
                        </ol>
                    </section>
                ) : null}

                {deciding ? (
                    <form className="k-card grid gap-4 p-4" onSubmit={submit} noValidate aria-labelledby="case-decide">
                        <fieldset className="k-choices">
                            <legend id="case-decide">Decide</legend>
                            <div className="k-choices__list">
                                {offered.map((outcome) => (
                                    <label key={outcome.value} className="k-chip">
                                        <input
                                            type="radio"
                                            name="outcome"
                                            value={outcome.value}
                                            checked={form.data.outcome === outcome.value}
                                            onChange={() => pick(outcome.value)}
                                        />
                                        {outcome.label}
                                        <kbd className="k-kbd" aria-hidden="true">
                                            {outcome.key}
                                        </kbd>
                                    </label>
                                ))}
                            </div>
                            <p className="k-hint k-report__hint" aria-live="polite">
                                {chosen
                                    ? chosen.hint(item.target_type, item.held)
                                    : 'Pick an outcome. Everything you decide is in the audit log.'}
                            </p>
                            {form.errors.outcome ? <p className="k-error">{form.errors.outcome}</p> : null}
                        </fieldset>

                        {form.data.outcome === 'suspended' ? (
                            <TextField
                                label="Days"
                                name="days"
                                type="number"
                                min={1}
                                max={365}
                                className="k-num max-w-[120px]"
                                value={form.data.days}
                                onChange={(event) => form.setData('days', Number(event.target.value))}
                                error={form.errors.days}
                            />
                        ) : null}

                        <TextArea
                            id="case-reason"
                            label={
                                form.data.outcome === 'dismissed' || form.data.outcome === ''
                                    ? 'Reason (for the record; only staff read it)'
                                    : `Reason (@${item.person.handle} reads this)`
                            }
                            name="reason"
                            rows={2}
                            maxLength={reason_limit}
                            value={form.data.reason}
                            onChange={(event) => form.setData('reason', event.target.value)}
                            onKeyDown={submitOnCommand}
                            error={form.errors.reason}
                            hint={`${form.data.reason.length} / ${reason_limit}`}
                        />

                        <div className="flex flex-wrap items-center justify-end gap-2">
                            <Button type="submit" variant="primary" disabled={form.processing || !form.data.outcome}>
                                {form.processing ? 'Deciding…' : `Decide${chosen ? `: ${chosen.label}` : ''}`}
                            </Button>
                        </div>
                    </form>
                ) : open ? (
                    <p className="k-card m-0 flex items-center gap-2 p-4 text-sm text-muted">
                        <Icon name="flag" size={15} />
                        {item.why_not ?? 'You can read this case but not decide it.'}
                    </p>
                ) : item.latest ? (
                    <section className="k-card grid gap-1 p-4 text-sm" aria-label="Decided">
                        <Decision decision={item.latest} />
                    </section>
                ) : null}

                <section className="grid gap-2" aria-labelledby="case-history">
                    <h2 id="case-history" className="m-0 text-sm font-semibold">
                        Decisions about @{item.person.handle}
                    </h2>
                    {item.history.length === 0 ? (
                        <p className="m-0 text-sm text-muted">None.</p>
                    ) : (
                        <ol className="m-0 grid list-none divide-y divide-line p-0">
                            {item.history.map((decision) => (
                                <li key={decision.id} className="grid gap-1 py-2 text-sm">
                                    <Decision decision={decision} />
                                </li>
                            ))}
                        </ol>
                    )}
                </section>
            </div>
        </DeskLayout>
    );
}

function Decision({ decision }: { decision: PastDecision }) {
    return (
        <>
            <div className="flex flex-wrap items-center gap-2">
                <span className="font-semibold">
                    {VERB[decision.outcome]}
                    {decision.outcome === 'suspended' && decision.days ? ` for ${decision.days} days` : ''}
                </span>
                <span className="text-muted">
                    {KIND[decision.target_type].toLowerCase()} ·{' '}
                    {decision.by ? `@${decision.by}` : 'a former staff member'}
                </span>
                {decision.reversed ? <span className="k-chip k-chip--accent">Reversed</span> : null}
                <time className="ml-auto text-xs text-muted" dateTime={decision.decided}>
                    {when(decision.decided)}
                </time>
            </div>
            <p className="m-0 break-words text-muted" dir="auto">
                {decision.reason}
            </p>
        </>
    );
}
