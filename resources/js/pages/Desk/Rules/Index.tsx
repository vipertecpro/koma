import { Form, Head, router } from '@inertiajs/react';
import { Button, Card, Icon, SelectField, TextField } from '@koma/ui';
import { useState } from 'react';

import DeskLayout, { DeskEmpty } from '@/layouts/DeskLayout';
import type { Rule } from '@/types';

type Kind = Rule['kind'];

const KINDS: { value: Kind; heading: string; option: string; label: string; hint: string }[] = [
    {
        value: 'word',
        heading: 'Words and phrases',
        option: 'A word or phrase',
        label: 'Word or phrase',
        hint: 'Matches whole words, in any case. In Chinese, Japanese, Korean or Thai it matches anywhere.',
    },
    {
        value: 'link',
        heading: 'Sites',
        option: 'A site',
        label: 'Site',
        hint: 'Such as example.com. Catches every address on it, www. and other subdomains too.',
    },
    {
        value: 'spoiler',
        heading: 'Spoiler keywords',
        option: 'A spoiler keyword',
        label: 'Spoiler keyword',
        hint: 'Checked only when the spoiler switch is off. Turning it on is all a fan needs to do.',
    },
];

const ACTIONS: { value: Rule['action']; label: string; hint: string }[] = [
    { value: 'refuse', label: 'Refuse', hint: 'Nothing is posted. The fan is told what to take out.' },
    {
        value: 'hold',
        label: 'Hold for review',
        hint: "It's posted but hidden from everyone else until a moderator decides on the Proof desk. The fan isn't told which rule.",
    },
];

function added(iso: string): string {
    return new Date(iso).toLocaleDateString(undefined, { dateStyle: 'medium' });
}

/**
 * The words, sites and spoiler keywords Koma refuses or holds. Staff who review content read the
 * list; admins and the owner add and delete rules. A rule applies to everything written after it,
 * on the website and in the app.
 */
export default function Index({
    rules,
    can_manage,
    limits,
}: {
    rules: Rule[];
    can_manage: boolean;
    limits: { rules: number; pattern: number; note: number };
}) {
    const [kind, setKind] = useState<Kind>('word');
    const [action, setAction] = useState<Rule['action']>('refuse');
    const chosen = KINDS.find((each) => each.value === kind) ?? KINDS[0];

    return (
        <DeskLayout
            title="Rules"
            description="Words, sites and spoiler keywords that Koma refuses, or holds for the Proof desk, whenever a post, comment or reply is written."
        >
            <Head title="Rules · The Desk" />

            <div className="grid max-w-[860px] gap-4">
                {can_manage ? (
                    <Card>
                        <Form
                            action="/desk/rules"
                            method="post"
                            resetOnSuccess
                            options={{ preserveScroll: true }}
                            onSuccess={() => {
                                setKind('word');
                                setAction('refuse');
                            }}
                            className="grid gap-4"
                        >
                            {({ errors, processing }) => (
                                <>
                                    <h2 className="m-0 text-base font-semibold">Add a rule</h2>
                                    <div className="grid gap-4 sm:grid-cols-[minmax(0,14rem)_minmax(0,1fr)]">
                                        <SelectField
                                            label="What it catches"
                                            name="kind"
                                            value={kind}
                                            onChange={(event) => setKind(event.target.value as Kind)}
                                            error={errors.kind}
                                        >
                                            {KINDS.map((each) => (
                                                <option key={each.value} value={each.value}>
                                                    {each.option}
                                                </option>
                                            ))}
                                        </SelectField>
                                        <TextField
                                            label={chosen.label}
                                            name="pattern"
                                            required
                                            maxLength={limits.pattern * 2}
                                            hint={chosen.hint}
                                            error={errors.pattern}
                                            dir="auto"
                                            autoComplete="off"
                                        />
                                    </div>
                                    <fieldset className="k-choices">
                                        <legend>What happens</legend>
                                        <div className="k-choices__list">
                                            {ACTIONS.map((each) => (
                                                <label key={each.value} className="k-chip">
                                                    <input
                                                        type="radio"
                                                        name="action"
                                                        value={each.value}
                                                        checked={action === each.value}
                                                        onChange={() => setAction(each.value)}
                                                    />
                                                    {each.label}
                                                </label>
                                            ))}
                                        </div>
                                        <p className="m-0 text-sm text-muted" aria-live="polite">
                                            {ACTIONS.find((each) => each.value === action)?.hint}
                                        </p>
                                        {errors.action ? (
                                            <span className="k-error" role="alert">
                                                {errors.action}
                                            </span>
                                        ) : null}
                                    </fieldset>
                                    <TextField
                                        label="Why (optional)"
                                        name="note"
                                        maxLength={limits.note}
                                        hint="For other staff. Fans never see it."
                                        error={errors.note}
                                        dir="auto"
                                    />
                                    <div className="flex flex-wrap items-center justify-between gap-3">
                                        <p className="m-0 text-xs text-subtle">
                                            <span className="k-num">{rules.length}</span> of{' '}
                                            <span className="k-num">{limits.rules}</span> rules in use.
                                        </p>
                                        <Button type="submit" disabled={processing}>
                                            Add rule
                                        </Button>
                                    </div>
                                </>
                            )}
                        </Form>
                    </Card>
                ) : (
                    <p className="m-0 text-sm text-muted">
                        Admins and the owner add and delete rules. Anything a rule holds waits on the Proof desk.
                    </p>
                )}

                {rules.length === 0 ? (
                    <Card padded={false}>
                        <DeskEmpty title="No rules yet">
                            Without rules, everything fans write goes up and reports alone bring it here.
                        </DeskEmpty>
                    </Card>
                ) : (
                    KINDS.map((each) => {
                        const group = rules.filter((rule) => rule.kind === each.value);
                        return group.length === 0 ? null : (
                            <section key={each.value} className="grid gap-2" aria-labelledby={`rules-${each.value}`}>
                                <h2 id={`rules-${each.value}`} className="m-0 text-sm font-semibold">
                                    {each.heading}{' '}
                                    <span className="k-num font-normal text-muted">({group.length})</span>
                                </h2>
                                <Card padded={false} className="overflow-hidden">
                                    <ul className="m-0 list-none p-0">
                                        {group.map((rule) => (
                                            <RuleRow key={rule.id} rule={rule} canManage={can_manage} />
                                        ))}
                                    </ul>
                                </Card>
                            </section>
                        );
                    })
                )}
            </div>
        </DeskLayout>
    );
}

function RuleRow({ rule, canManage }: { rule: Rule; canManage: boolean }) {
    const [confirming, setConfirming] = useState(false);

    return (
        <li className="grid gap-1.5 border-t border-line px-4 py-3 first:border-t-0">
            <div className="flex flex-wrap items-center gap-2">
                <span className="font-medium break-all text-fg" dir="auto">
                    {rule.kind === 'link' ? rule.pattern : `“${rule.pattern}”`}
                </span>
                <span className={rule.action === 'refuse' ? 'k-chip k-chip--danger' : 'k-chip k-chip--warn'}>
                    {rule.action === 'refuse' ? 'Refuse' : 'Hold for review'}
                </span>
                {rule.holds > 0 ? (
                    <span className="text-xs text-muted">
                        Held <span className="k-num">{rule.holds}</span>
                        {rule.waiting > 0 ? (
                            <>
                                , <span className="k-num">{rule.waiting}</span> waiting
                            </>
                        ) : null}
                    </span>
                ) : null}
                {canManage ? (
                    <span className="ml-auto flex items-center gap-2">
                        {confirming ? (
                            <>
                                <span className="text-xs text-muted">Delete it?</span>
                                <Button
                                    size="sm"
                                    variant="danger"
                                    onClick={() =>
                                        router.delete(`/desk/rules/${rule.id}`, {
                                            preserveScroll: true,
                                            onFinish: () => setConfirming(false),
                                        })
                                    }
                                >
                                    Delete
                                </Button>
                                <Button size="sm" variant="ghost" onClick={() => setConfirming(false)}>
                                    Keep
                                </Button>
                            </>
                        ) : (
                            <Button
                                size="sm"
                                variant="ghost"
                                aria-label={`Delete the rule for ${rule.pattern}`}
                                onClick={() => setConfirming(true)}
                            >
                                <Icon name="trash" size={15} />
                            </Button>
                        )}
                    </span>
                ) : null}
            </div>
            {rule.note ? (
                <p className="m-0 text-sm break-words text-muted" dir="auto">
                    {rule.note}
                </p>
            ) : null}
            <p className="m-0 text-xs text-subtle">
                Added {added(rule.created)}
                {rule.created_by ? ` by @${rule.created_by}` : ''}
            </p>
        </li>
    );
}
