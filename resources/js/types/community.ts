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
