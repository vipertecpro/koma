import { Form, Head, Link, router } from '@inertiajs/react';
import { Button, Card } from '@koma/ui';
import { useState } from 'react';

import { timeAgo } from '@/components/Post';
import DeskLayout, { DeskEmpty, DeskTableFooter } from '@/layouts/DeskLayout';
import { timerLabel } from '@/messages';
import type { DeskConversation } from '@/types/desk-conversations';

/**
 * Conversations for staff, newest first: who talked, how much and when, never what. A message's
 * text is shown only once it has been reported, on the conversation's own page.
 */
export default function Index({
    conversations,
    older,
    filters,
}: {
    conversations: DeskConversation[];
    older: number | null;
    filters: { person: string };
}) {
    const [loading, setLoading] = useState(false);

    return (
        <DeskLayout
            title="Conversations"
            description="Private messages, as metadata only: participants, counts and dates. Bodies stay private unless a message is reported."
        >
            <Head title="Conversations · The Desk" />
            <Form action="/desk/conversations" method="get" className="mb-4 flex w-full gap-2 sm:w-auto">
                <label className="sr-only" htmlFor="person">
                    Participant's handle
                </label>
                <input
                    id="person"
                    name="person"
                    defaultValue={filters.person}
                    placeholder="@handle"
                    maxLength={31}
                    className="k-input k-input--search h-9 text-sm sm:w-64"
                    type="search"
                />
                <Button type="submit" size="sm">
                    Filter
                </Button>
            </Form>

            <Card padded={false} className="overflow-hidden">
                <div className="overflow-x-auto">
                    <table className="k-table min-w-[760px] [&_td]:py-2.5">
                        <thead>
                            <tr>
                                <th>Conversation</th>
                                <th>Participants</th>
                                <th className="text-right">Members</th>
                                <th className="text-right">Messages</th>
                                <th>Reported</th>
                                <th>Last message</th>
                            </tr>
                        </thead>
                        <tbody>
                            {conversations.map((conversation) => (
                                <tr key={conversation.id}>
                                    <td>
                                        <Link
                                            href={`/desk/conversations/${conversation.id}`}
                                            className="font-medium text-fg no-underline hover:text-accent"
                                        >
                                            {conversation.kind === 'group' ? 'Group' : 'One-to-one'}
                                        </Link>
                                        <span className="block font-mono text-xs text-subtle">
                                            #{conversation.id}
                                            {conversation.disappear_after
                                                ? ` · disappears after ${timerLabel(conversation.disappear_after)}`
                                                : ''}
                                        </span>
                                    </td>
                                    <td className="text-muted">
                                        {conversation.participants.map((handle) => `@${handle}`).join(', ')}
                                        {conversation.members_count > conversation.participants.length ? ' …' : ''}
                                    </td>
                                    <td className="k-num">{conversation.members_count}</td>
                                    <td className="k-num">{conversation.messages_count}</td>
                                    <td>
                                        {conversation.reported > 0 ? (
                                            <span className="k-chip k-chip--danger">{conversation.reported}</span>
                                        ) : (
                                            <span className="text-subtle">None</span>
                                        )}
                                    </td>
                                    <td className="whitespace-nowrap text-muted">
                                        {conversation.last_message_at ? (
                                            <time dateTime={conversation.last_message_at}>
                                                {timeAgo(conversation.last_message_at)}
                                            </time>
                                        ) : (
                                            'None yet'
                                        )}
                                    </td>
                                </tr>
                            ))}
                        </tbody>
                    </table>
                </div>
                {conversations.length === 0 ? (
                    <DeskEmpty title={filters.person ? 'No conversations' : 'No conversations yet'}>
                        {filters.person
                            ? `Nobody with that handle is in a conversation.`
                            : 'Conversations show up here as fans start them.'}
                    </DeskEmpty>
                ) : (
                    <DeskTableFooter
                        action={
                            older ? (
                                <Button
                                    size="sm"
                                    disabled={loading}
                                    onClick={() =>
                                        router.reload({
                                            only: ['conversations', 'older'],
                                            data: { before: older },
                                            onStart: () => setLoading(true),
                                            onFinish: () => setLoading(false),
                                        })
                                    }
                                >
                                    {loading ? 'Loading…' : 'Older'}
                                </Button>
                            ) : null
                        }
                    >
                        <span className="k-num">{conversations.length}</span>{' '}
                        {conversations.length === 1 ? 'conversation' : 'conversations'} shown
                    </DeskTableFooter>
                )}
            </Card>
        </DeskLayout>
    );
}
