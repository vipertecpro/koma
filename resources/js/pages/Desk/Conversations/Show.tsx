import { Head, Link } from '@inertiajs/react';
import { Button, Card, Icon } from '@koma/ui';
import { useState } from 'react';

import DeskLayout, { DeskEmpty } from '@/layouts/DeskLayout';
import { send, timerLabel } from '@/messages';
import type { DeskConversationDetail, DeskMember, ReportedMessage } from '@/types/desk-conversations';

const STATUS: Record<DeskMember['status'], string> = {
    active: 'In it',
    request: 'Not yet accepted',
    declined: 'Declined',
    left: 'Left',
    removed: 'Removed',
};

function when(iso: string | null): string {
    return iso ? new Date(iso).toLocaleString('en-GB', { dateStyle: 'medium', timeStyle: 'short' }) : '—';
}

/**
 * One conversation for staff: its members and their dates, and the messages fans have reported.
 * Opening this page is audited; so is every reported message whose text is shown.
 */
export default function Show({
    detail,
    can_read_reported,
}: {
    detail: DeskConversationDetail;
    can_read_reported: boolean;
}) {
    const { conversation } = detail;

    return (
        <DeskLayout
            title={`${conversation.kind === 'group' ? 'Group' : 'One-to-one'} #${conversation.id}`}
            description="Metadata only. Opening this page was written to the audit log."
            back={{ href: '/desk/conversations', label: 'Conversations' }}
        >
            <Head title={`Conversation #${conversation.id} · The Desk`} />
            <div className="grid gap-6">
                <Card title="About">
                    <dl className="m-0 grid grid-cols-[auto_1fr] gap-x-6 gap-y-2 text-sm">
                        <dt className="text-muted">Started</dt>
                        <dd className="m-0">{when(conversation.created_at)}</dd>
                        <dt className="text-muted">Started by</dt>
                        <dd className="m-0">{detail.created_by ? `@${detail.created_by}` : 'A deleted account'}</dd>
                        <dt className="text-muted">Members</dt>
                        <dd className="k-num m-0 text-left">{conversation.members_count}</dd>
                        <dt className="text-muted">Messages</dt>
                        <dd className="k-num m-0 text-left">{conversation.messages_count}</dd>
                        <dt className="text-muted">Last message</dt>
                        <dd className="m-0">{when(conversation.last_message_at)}</dd>
                        <dt className="text-muted">Disappearing</dt>
                        <dd className="m-0">{timerLabel(conversation.disappear_after)}</dd>
                    </dl>
                </Card>

                <Card title="Members" padded={false} className="overflow-hidden">
                    <div className="overflow-x-auto">
                        <table className="k-table min-w-[720px] [&_td]:py-2.5">
                            <thead>
                                <tr>
                                    <th>Person</th>
                                    <th>Role</th>
                                    <th>Status</th>
                                    <th>Invited by</th>
                                    <th>Joined</th>
                                    <th>Left</th>
                                </tr>
                            </thead>
                            <tbody>
                                {detail.members.map((member) => (
                                    <tr key={member.handle}>
                                        <td>
                                            <span className="block font-medium text-fg">{member.name}</span>
                                            <span className="block font-mono text-xs text-subtle">
                                                @{member.handle}
                                            </span>
                                        </td>
                                        <td>{member.role === 'admin' ? 'Admin' : 'Member'}</td>
                                        <td>{STATUS[member.status]}</td>
                                        <td className="text-muted">
                                            {member.invited_by ? `@${member.invited_by}` : '—'}
                                        </td>
                                        <td className="whitespace-nowrap text-muted">{when(member.joined_at)}</td>
                                        <td className="whitespace-nowrap text-muted">{when(member.left_at)}</td>
                                    </tr>
                                ))}
                            </tbody>
                        </table>
                    </div>
                </Card>

                <Card title="Reported messages" padded={false} className="overflow-hidden">
                    {detail.reported.length === 0 ? (
                        <DeskEmpty title="Nothing reported">
                            Message text is never shown here unless a fan reports the message.
                        </DeskEmpty>
                    ) : (
                        <ul className="m-0 list-none p-0">
                            {detail.reported.map((message) => (
                                <Reported
                                    key={message.id}
                                    conversationId={conversation.id}
                                    message={message}
                                    canRead={can_read_reported}
                                />
                            ))}
                        </ul>
                    )}
                </Card>

                <p className="m-0 text-xs text-subtle">
                    Looking for a person instead?{' '}
                    <Link href="/desk/people" className="k-link">
                        Find them in People
                    </Link>
                    .
                </p>
            </div>
        </DeskLayout>
    );
}

/** A reported message. Its text is fetched only when asked for, and the request is audited. */
function Reported({
    conversationId,
    message,
    canRead,
}: {
    conversationId: number;
    message: ReportedMessage;
    canRead: boolean;
}) {
    const [body, setBody] = useState<string | null>(null);
    const [busy, setBusy] = useState(false);
    const [error, setError] = useState<string | null>(null);

    const reveal = async () => {
        setBusy(true);
        setError(null);
        try {
            const response = await send('POST', `/desk/conversations/${conversationId}/reported/${message.id}`);
            if (response.status === 429) {
                setError(
                    `Too many reveals. Try again in ${response.headers.get('Retry-After') ?? 'a minute'} seconds.`,
                );
            } else if (!response.ok) {
                setError("This message can't be shown. It may have disappeared.");
            } else {
                setBody(((await response.json()) as { body: string }).body);
            }
        } catch {
            setError('The Desk could not be reached. Try again.');
        } finally {
            setBusy(false);
        }
    };

    return (
        <li className="grid gap-2 border-t border-line px-4 py-3 first:border-t-0">
            <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-sm">
                <span className="font-medium">{message.author ? `@${message.author}` : 'A deleted account'}</span>
                <span className="text-muted">sent {when(message.sent_at)}</span>
                <span className="k-chip k-chip--danger">
                    {message.reports_count} {message.reports_count === 1 ? 'report' : 'reports'}
                </span>
                {canRead && body === null ? (
                    <Button size="sm" className="ml-auto" disabled={busy} onClick={() => void reveal()}>
                        <Icon name="eye" size={14} />
                        {busy ? 'Opening…' : 'Show text'}
                    </Button>
                ) : null}
            </div>
            {body !== null ? (
                <p className="m-0 rounded-md bg-surface-2 px-3 py-2 text-sm whitespace-pre-wrap" dir="auto">
                    {body}
                </p>
            ) : null}
            {error ? <p className="m-0 text-xs text-danger">{error}</p> : null}
            {!canRead ? (
                <p className="m-0 text-xs text-subtle">Only moderators and admins can read reported messages.</p>
            ) : body !== null ? (
                <p className="m-0 text-xs text-subtle">Showing this was written to the audit log.</p>
            ) : null}
        </li>
    );
}
