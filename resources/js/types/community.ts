/** Track C (community): clubs, pages, events and the market, as Koma sends them. */
import type { PersonSummary } from '@/types';

export type ClubRole = 'owner' | 'moderator' | 'member';

export interface ClubCard {
    slug: string;
    name: string;
    description: string;
    private: boolean;
    members_count: number;
    series_title: string | null;
    series_slug: string | null;
}

export interface ClubDetail {
    slug: string;
    name: string;
    description: string;
    private: boolean;
    members_count: number;
    series: { slug: string; title: string; theme_colour: string | null } | null;
    created_at: string;
}

export interface ClubStanding {
    role: ClubRole | null;
    requested: boolean;
}

export interface ClubMember {
    person: PersonSummary;
    role: ClubRole;
    joined_at: string;
}

export interface ClubNotice {
    id: number;
    title: string;
    body: string;
    pinned: boolean;
    author: PersonSummary | null;
    posted_at: string;
}

export interface JoinRequest {
    person: PersonSummary;
    message: string;
    asked_at: string;
}

export type PageKind = 'studio' | 'creator' | 'fan_group';

export const PAGE_KINDS: { value: PageKind; label: string; hint: string }[] = [
    { value: 'studio', label: 'Studio', hint: 'An animation studio, publisher or label.' },
    { value: 'creator', label: 'Creator', hint: 'An artist, writer, cosplayer or translator.' },
    { value: 'fan_group', label: 'Fan group', hint: 'A fansite, a society or a convention crew.' },
];

export interface PageCard {
    slug: string;
    name: string;
    kind: PageKind;
    about: string;
    followers_count: number;
    verified: boolean;
}

export interface PageDetail extends PageCard {
    website: string | null;
    created_at: string;
}

export interface PageStanding {
    role: 'owner' | 'manager' | null;
    following: boolean;
}

export interface PageManager {
    person: PersonSummary;
    role: 'owner' | 'manager';
    added_at: string;
}

export interface PageVerification {
    id: number;
    status: 'pending' | 'approved' | 'declined';
    evidence: string;
    note: string | null;
    requested_by: string | null;
    requested_at: string;
    reviewed_at: string | null;
}
