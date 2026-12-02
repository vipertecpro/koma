/** The signed-in person, as HandleInertiaRequests shares them with every page. */
export interface Me {
    id: number;
    name: string;
    handle: string;
    email: string;
    avatar_url: string | null;
    verified_email: boolean;
    two_factor: boolean;
    is_staff: boolean;
    standing: 'active' | 'suspended' | 'banned';
}

/** Props every page receives from HandleInertiaRequests::share. */
export interface SharedProps {
    name: string;
    version: string;
    repository: string;
    auth: { user: Me | null };
    status: string | null;
    [key: string]: unknown;
}

export interface Link {
    label: string;
    url: string;
}

export interface Profile {
    id: number;
    name: string;
    handle: string;
    bio: string | null;
    pronouns: string | null;
    links: Link[];
    favourite_genres: string[];
    avatar_url: string | null;
    cover_url: string | null;
    followers_count: number;
    following_count: number;
    verified: boolean;
    joined: string;
}

export interface PersonSummary {
    id: number;
    name: string;
    handle: string;
    avatar_url: string | null;
    verified: boolean;
    bio: string | null;
}
