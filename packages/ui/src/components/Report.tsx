import { useEffect, useId, useState } from 'react';
import type { FormEvent } from 'react';

import { Button } from './Button';
import { TextArea } from './Field';
import { Sheet } from './Sheet';

/**
 * Every reason a fan can report something for, in the order the sheet shows them. The keys match
 * `REASONS` in the server's `src/actions/reports.rs` and the `reports_reason_check` constraint; a
 * test on the server reads this file to keep the three in step.
 */
export const REPORT_REASONS = [
    { key: 'spoiler', label: 'Unmarked spoiler', hint: 'Gives away a plot point without the spoiler switch on.' },
    { key: 'spam', label: 'Spam or scam', hint: 'Ads, fake giveaways, the same thing posted over and over.' },
    {
        key: 'harassment',
        label: 'Harassment or bullying',
        hint: 'Aimed at someone: insults, pile-ons, threats to expose them.',
    },
    {
        key: 'hate',
        label: 'Hate speech',
        hint: 'Attacks people for who they are: religion, caste, race, gender, disability.',
    },
    { key: 'sexual', label: 'Sexual content', hint: 'Nudity or sexual material, here where it doesn’t belong.' },
    {
        key: 'child_safety',
        label: 'Sexualises a minor',
        hint: 'Goes to the top of the queue. Characters who are children count.',
    },
    { key: 'violence', label: 'Violence or threats', hint: 'Threatens or celebrates hurting someone.' },
    {
        key: 'self_harm',
        label: 'Self-harm or suicide',
        hint: 'If someone is in danger right now, call 112 (or your local emergency number) first.',
    },
    { key: 'impersonation', label: 'Pretending to be someone', hint: 'Poses as another fan, a creator or a studio.' },
    {
        key: 'privacy',
        label: 'Shares private information',
        hint: 'Someone’s address, phone number, real name or photos, shared without their say.',
    },
    {
        key: 'copyright',
        label: 'Pirated episodes or stolen art',
        hint: 'Links to pirated streams, or art posted without the artist’s credit or consent.',
    },
    { key: 'other', label: 'Something else', hint: 'Tell us what’s wrong in the note.' },
] as const;

export type ReportReason = (typeof REPORT_REASONS)[number]['key'];

/** What is being reported: a type and an id the server checks, and how to name it in the sheet. */
export interface ReportTarget {
    type: 'post' | 'comment' | 'user' | 'message';
    id: number;
    /** "this post", "this comment", "this message", "@ren". */
    label: string;
}

export interface ReportPayload {
    target_type: ReportTarget['type'];
    target_id: number;
    reason: ReportReason;
    note: string;
}

/** How the page sends a report, so the sheet stays free of any router. */
export type SendReport = (
    payload: ReportPayload,
    callbacks: { onSuccess: () => void; onError: (errors: Record<string, string>) => void; onFinish: () => void },
) => void;

const NOTE_LIMIT = 500;

/**
 * The report sheet: pick a reason, add a note if it helps, send. Nothing here tells the other fan,
 * and the reporter hears back without learning who decided.
 */
export function ReportSheet({
    open,
    onClose,
    target,
    send,
}: {
    open: boolean;
    onClose: () => void;
    target: ReportTarget;
    send: SendReport;
}) {
    const [reason, setReason] = useState<ReportReason | null>(null);
    const [note, setNote] = useState('');
    const [errors, setErrors] = useState<Record<string, string>>({});
    const [busy, setBusy] = useState(false);
    const legend = useId();
    const chosen = REPORT_REASONS.find((option) => option.key === reason);

    // Each time the sheet opens it starts clean.
    useEffect(() => {
        if (open) {
            setReason(null);
            setNote('');
            setErrors({});
        }
    }, [open]);

    function submit(event: FormEvent) {
        event.preventDefault();
        if (!reason) {
            setErrors({ reason: 'Pick what’s wrong.' });
            return;
        }
        setBusy(true);
        send(
            { target_type: target.type, target_id: target.id, reason, note: note.trim() },
            { onSuccess: onClose, onError: setErrors, onFinish: () => setBusy(false) },
        );
    }

    const general = errors.target_id ?? errors.target_type;

    return (
        <Sheet open={open} onClose={onClose} title={`Report ${target.label}`}>
            <form className="k-report" onSubmit={submit} noValidate>
                <fieldset className="k-choices" aria-describedby={errors.reason ? `${legend}-error` : undefined}>
                    <legend id={legend}>What’s wrong with it?</legend>
                    <div className="k-choices__list">
                        {REPORT_REASONS.map((option) => (
                            <label key={option.key} className="k-chip">
                                <input
                                    type="radio"
                                    name="reason"
                                    value={option.key}
                                    checked={reason === option.key}
                                    onChange={() => {
                                        setReason(option.key);
                                        setErrors({});
                                    }}
                                />
                                {option.label}
                            </label>
                        ))}
                    </div>
                    <p className="k-hint k-report__hint" aria-live="polite">
                        {chosen ? chosen.hint : 'Staff read every report. Nobody is told who sent it.'}
                    </p>
                    {errors.reason ? (
                        <p id={`${legend}-error`} className="k-error">
                            {errors.reason}
                        </p>
                    ) : null}
                </fieldset>

                <TextArea
                    label={reason === 'other' ? 'What’s wrong?' : 'Anything we should know? (optional)'}
                    name="note"
                    rows={3}
                    maxLength={NOTE_LIMIT}
                    value={note}
                    onChange={(event) => setNote(event.target.value)}
                    error={errors.note}
                    hint={`${note.length} / ${NOTE_LIMIT}`}
                />

                {general ? <p className="k-error">{general}</p> : null}

                <div className="k-report__actions">
                    <Button type="button" variant="ghost" onClick={onClose}>
                        Cancel
                    </Button>
                    <Button type="submit" variant="primary" disabled={busy}>
                        {busy ? 'Sending…' : 'Send report'}
                    </Button>
                </div>
            </form>
        </Sheet>
    );
}
