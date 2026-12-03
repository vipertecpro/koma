/** Track D: The Desk's view of conversations, as `src/actions/conversation_desk.rs` shapes it. */

export interface DeskConversation {
    id: number;
    kind: 'direct' | 'group';
    members_count: number;
    messages_count: number;
    disappear_after: number | null;
    /** Up to four handles, admins first. */
    participants: string[];
    reported: number;
    created_at: string;
    last_message_at: string | null;
}

export interface DeskMember {
    handle: string;
    name: string;
    role: 'admin' | 'member';
    status: 'active' | 'request' | 'declined' | 'left' | 'removed';
    invited_by: string | null;
    joined_at: string;
    accepted_at: string | null;
    left_at: string | null;
}

export interface ReportedMessage {
    id: number;
    author: string | null;
    sent_at: string;
    reports_count: number;
    first_reported_at: string | null;
}

export interface DeskConversationDetail {
    conversation: DeskConversation;
    created_by: string | null;
    members: DeskMember[];
    reported: ReportedMessage[];
}
