/** Props every page receives from HandleInertiaRequests::share. */
export interface SharedProps {
    status: string | null;
    [key: string]: unknown;
}

/** The signed-in fan, from the API's /me and /tokens. */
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

export interface ProfileLink {
    label: string;
    url: string;
}

/** What everyone may see about a fan. Image URLs arrive absolute (KomaApi prefixes them). */
export interface Profile {
    id: number;
    name: string;
    handle: string;
    bio: string | null;
    pronouns: string | null;
    links: ProfileLink[];
    favourite_genres: string[];
    avatar_url: string | null;
    cover_url: string | null;
    followers_count: number;
    following_count: number;
    verified: boolean;
    joined: string;
}

/** A one-line fan, for lists such as followers. */
export interface PersonSummary {
    id: number;
    name: string;
    handle: string;
    avatar_url: string | null;
    verified: boolean;
    bio: string | null;
}

/** A series in the catalogue, as the API's SeriesCard sends it. */
export interface SeriesCard {
    id: number;
    slug: string;
    title: string;
    title_native: string | null;
    format: string;
    status: string;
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

export type WatchStatus = 'watching' | 'completed' | 'planned' | 'paused' | 'dropped';

/** The fan's watchlist entry for one series. */
export interface WatchlistEntry {
    series_id: number;
    status: WatchStatus;
    progress: number;
    score: number | null;
}
