import { Head, Link, router } from '@inertiajs/react';
import { Avatar, Button, EmptyState, REPORT_REASONS } from '@koma/ui';
import { useState } from 'react';

import SettingsLayout, { SettingsBody, SettingsSection } from '@/layouts/SettingsLayout';
import type { ListedPerson, MyDecision, MyReport } from '@/types';

/**
 * Settings → Safety: everyone you've blocked or muted, what you've reported, and what the
 * moderators decided about your things. Blocking works both ways and ends any follow between you;
 * muting only quiets them for you. Neither tells the other person, nobody is told who reported
 * them, and nobody is told which moderator decided.
 */
export default function Safety({
    blocked,
    muted,
    limit,
    reports,
    older_reports,
    decisions,
    older_decisions,
}: {
    blocked: ListedPerson[];
    muted: ListedPerson[];
    limit: number;
    reports: MyReport[];
    older_reports: number | null;
    decisions: MyDecision[];
    older_decisions: number | null;
}) {
    return (
        <SettingsLayout>
            <Head title="Safety settings" />

            <SettingsSection
                title="Blocked"
                description="They can't see your profile, posts or comments, follow you, reply to you or mention you, and you won't see theirs."
            >
                <PeopleList
                    people={blocked}
                    limit={limit}
                    action="Unblock"
                    path="block"
                    empty="You haven't blocked anyone. Block someone from the menu on their profile."
                />
            </SettingsSection>

            <SettingsSection
                title="Muted"
                description="Their posts and comments stay out of your feeds and threads. Their profile still opens if you go looking, and they aren't told."
            >
                <PeopleList
                    people={muted}
                    limit={limit}
                    action="Unmute"
                    path="mute"
                    empty="You haven't muted anyone. Mute someone from the menu on their profile."
                />
            </SettingsSection>

            <SettingsSection
                title="Your reports"
                description="What you've reported and where each one stands. Staff read every report; the person you reported isn't told it was you."
            >
                <ReportList reports={reports} older={older_reports} />
            </SettingsSection>

            <SettingsSection
                title="From the moderators"
                description="When staff remove something of yours, warn you, or suspend or ban your account, it's listed here with their reason."
            >
                <DecisionList decisions={decisions} older={older_decisions} />
            </SettingsSection>
        </SettingsLayout>
    );
}

function PeopleList({
    people,
    limit,
    action,
    path,
    empty,
}: {
    people: ListedPerson[];
    limit: number;
    action: string;
    path: 'block' | 'mute';
    empty: string;
}) {
    if (people.length === 0) {
        return (
            <SettingsBody>
                <EmptyState title="Nobody here">{empty}</EmptyState>
            </SettingsBody>
        );
    }

    return (
        <SettingsBody className="gap-0 pt-2 sm:pt-3">
            <ul className="m-0 grid list-none divide-y divide-line p-0">
                {people.map((person) => (
                    <li key={person.id} className="flex items-center gap-3 py-3">
                        <Avatar src={person.avatar_url} name={person.name} size={36} />
                        <div className="grid min-w-0 flex-1">
                            <span className="truncate text-sm font-semibold">{person.name}</span>
                            <span className="truncate text-xs text-muted">
                                <Link href={`/@${person.handle}`} className="text-muted no-underline hover:text-fg">
                                    @{person.handle}
                                </Link>{' '}
                                · since {person.since}
                            </span>
                        </div>
                        <Button
                            variant="secondary"
                            size="sm"
                            aria-label={`${action} @${person.handle}`}
                            onClick={() => router.delete(`/@${person.handle}/${path}`, { preserveScroll: true })}
                        >
                            {action}
                        </Button>
                    </li>
                ))}
            </ul>
            {people.length >= limit ? (
                <p className="m-0 pt-3 text-xs text-subtle">Showing the {limit} most recent.</p>
            ) : null}
        </SettingsBody>
    );
}

const WHAT = { post: 'A post', comment: 'A comment', user: 'The profile of', message: 'A message' } as const;

/** What a reporter hears once staff decide: never which sanction, never who. */
const HEARD = { removed: 'Removed', action: 'Action taken', no_action: 'No rule broken', closed: 'Closed' } as const;

/** Your reports, newest first: what, whose, why, and whether it's still open. */
function ReportList({ reports, older }: { reports: MyReport[]; older: number | null }) {
    const [loading, setLoading] = useState(false);

    if (reports.length === 0) {
        return (
            <SettingsBody>
                <EmptyState title="No reports">
                    If something breaks the guidelines, report it from the flag on a post or comment, or the menu on a
                    profile.
                </EmptyState>
            </SettingsBody>
        );
    }

    return (
        <SettingsBody className="gap-0 pt-2 sm:pt-3">
            <ul className="m-0 grid list-none divide-y divide-line p-0">
                {reports.map((report) => (
                    <li key={report.id} className="flex items-center gap-3 py-3">
                        <div className="grid min-w-0 flex-1">
                            <span className="truncate text-sm font-semibold">
                                {WHAT[report.target_type]}
                                {report.about
                                    ? report.target_type === 'user'
                                        ? ` @${report.about}`
                                        : ` by @${report.about}`
                                    : ''}
                            </span>
                            <span className="truncate text-xs text-muted">
                                {REPORT_REASONS.find((reason) => reason.key === report.reason)?.label ?? report.reason}{' '}
                                ·{' '}
                                <time dateTime={report.filed}>
                                    {new Date(report.filed).toLocaleDateString(undefined, { dateStyle: 'medium' })}
                                </time>
                            </span>
                        </div>
                        <span
                            className={
                                report.outcome && report.outcome !== 'no_action' ? 'k-chip k-chip--accent' : 'k-chip'
                            }
                        >
                            {report.status === 'open' ? 'Waiting' : HEARD[report.outcome ?? 'closed']}
                        </span>
                    </li>
                ))}
            </ul>
            {older ? (
                <Button
                    className="mt-3 justify-self-center"
                    size="sm"
                    disabled={loading}
                    onClick={() =>
                        router.reload({
                            only: ['reports', 'older_reports'],
                            data: { before: older },
                            onStart: () => setLoading(true),
                            onFinish: () => setLoading(false),
                        })
                    }
                >
                    {loading ? 'Loading…' : 'Older reports'}
                </Button>
            ) : null}
        </SettingsBody>
    );
}

const YOUR = { post: 'your post', comment: 'your comment', user: 'your profile', message: 'your message' } as const;

function headline(decision: MyDecision): string {
    switch (decision.outcome) {
        case 'removed':
            return `We removed ${YOUR[decision.target_type]}`;
        case 'warned':
            return `A warning about ${YOUR[decision.target_type]}`;
        case 'suspended':
            return `Your account was suspended for ${decision.days} ${decision.days === 1 ? 'day' : 'days'}`;
        case 'banned':
            return 'Your account was banned';
    }
}

/** Decisions about your own things, newest first, with the moderators' reason. */
function DecisionList({ decisions, older }: { decisions: MyDecision[]; older: number | null }) {
    const [loading, setLoading] = useState(false);

    if (decisions.length === 0) {
        return (
            <SettingsBody>
                <EmptyState title="Nothing here">
                    If the moderators ever act on something of yours, you&rsquo;ll see what and why here.
                </EmptyState>
            </SettingsBody>
        );
    }

    return (
        <SettingsBody className="gap-0 pt-2 sm:pt-3">
            <ul className="m-0 grid list-none divide-y divide-line p-0">
                {decisions.map((decision) => (
                    <li key={decision.id} className="grid gap-1 py-3">
                        <div className="flex items-center gap-3">
                            <span className="min-w-0 flex-1 text-sm font-semibold">{headline(decision)}</span>
                            <span className={decision.reversed ? 'k-chip k-chip--accent' : 'k-chip k-chip--warn'}>
                                {decision.reversed ? 'Reversed' : 'Stands'}
                            </span>
                        </div>
                        <p className="m-0 text-sm break-words text-fg" dir="auto">
                            <span className="text-muted">Reason: </span>
                            {decision.reason}
                        </p>
                        {decision.excerpt ? (
                            <p className="m-0 line-clamp-2 text-xs break-words text-muted" dir="auto">
                                &ldquo;{decision.excerpt}&rdquo;
                            </p>
                        ) : null}
                        <span className="text-xs text-muted">
                            <time dateTime={decision.decided}>
                                {new Date(decision.decided).toLocaleDateString(undefined, { dateStyle: 'medium' })}
                            </time>
                            {decision.link ? (
                                <>
                                    {' · '}
                                    <Link href={decision.link} className="text-muted hover:text-fg">
                                        See it
                                    </Link>
                                </>
                            ) : null}
                        </span>
                        {/* Track B (safety): the appeal button joins here in area 5. */}
                    </li>
                ))}
            </ul>
            {older ? (
                <Button
                    className="mt-3 justify-self-center"
                    size="sm"
                    disabled={loading}
                    onClick={() =>
                        router.reload({
                            only: ['decisions', 'older_decisions'],
                            data: { decisions_before: older },
                            onStart: () => setLoading(true),
                            onFinish: () => setLoading(false),
                        })
                    }
                >
                    {loading ? 'Loading…' : 'Older decisions'}
                </Button>
            ) : null}
        </SettingsBody>
    );
}
