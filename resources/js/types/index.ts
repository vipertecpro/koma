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

export interface SeriesCard {
    id: number;
    slug: string;
    title: string;
    title_native: string | null;
    format: 'tv' | 'movie' | 'ova' | 'ona';
    status: 'airing' | 'finished' | 'upcoming';
    season: string | null;
    year: number | null;
    studio: string | null;
    genres: string[];
    episodes_count: number;
    watchers_count: number;
}

export interface EpisodeLine {
    number: number;
    title: string;
    aired: string | null;
    duration_minutes: number;
}

export interface WatchlistEntry {
    series_id: number;
    status: 'watching' | 'completed' | 'planned' | 'paused' | 'dropped';
    progress: number;
    score: number | null;
}
