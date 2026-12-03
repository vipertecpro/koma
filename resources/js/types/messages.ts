import type { ChatMessage, ChatSeen } from '@koma/ui';

/** Track D: private messages, as `src/actions/messages.rs` shapes them. */

export interface MessagePerson {
    id: number;
    name: string;
    handle: string;
    avatar_url: string | null;
    verified: boolean;
}

export interface Unread {
    /** Unread messages in accepted conversations. */
    inbox: number;
    /** Requests with something unread. */
    requests: number;
}

export interface Preview {
    id: number;
    by_me: boolean;
    author: string | null;
    text: string;
    at: string;
}

export interface ConversationCard {
    id: number;
    kind: 'direct' | 'group';
    title: string;
    people: MessagePerson[];
    members_count: number;
    last: Preview | null;
    unread: number;
    status: 'active' | 'request';
    disappear_after: number | null;
}

export interface ConversationList {
    folder: 'inbox' | 'requests';
    conversations: ConversationCard[];
    next: number | null;
    /** This page continues an earlier one: add it below what's shown. */
    continues: boolean;
    unread: Unread;
    read_receipts: boolean;
}

export interface MemberCard {
    person: MessagePerson;
    role: 'admin' | 'member';
    status: 'active' | 'request';
    is_me: boolean;
}

export interface ConversationView {
    id: number;
    kind: 'direct' | 'group';
    name: string | null;
    title: string;
    role: 'admin' | 'member';
    status: 'active' | 'request';
    members: MemberCard[];
    people: MessagePerson[];
    members_count: number;
    disappear_after: number | null;
    send_block: string | null;
    /** A one-to-one conversation nobody can write in any more. No reason is given. */
    closed: boolean;
    read_receipts: boolean;
    messages: ChatMessage[];
    next: number | null;
    more: boolean;
    /** Which messages this answer carries, so answers to overlapping requests fold in correctly. */
    window: 'newest' | 'before' | 'after';
    seen: ChatSeen[];
    read_message_id: number;
}

export interface MessageLimits {
    body: number;
    name: number;
    members: number;
    request_cap: number;
}

export interface Pulse {
    version: string;
    unread: Unread;
}
