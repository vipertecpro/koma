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

/**
 * A series in the catalogue, as the API's SeriesCard sends it. The cover is the key art on its
 * original host; the theme colour is taken from it, and a series page takes on that colour.
 */
export interface SeriesCard {
    id: number;
    slug: string;
    title: string;
    title_native: string | null;
    title_romaji: string | null;
    format: 'tv' | 'movie' | 'ova' | 'ona';
    status: 'airing' | 'finished' | 'upcoming';
    season: string | null;
    year: number | null;
    studio: string | null;
    genres: string[];
    episodes_count: number;
    watchers_count: number;
    cover_url: string | null;
    /** A hex colour such as "#e0707e". */
    theme_colour: string | null;
    /** Out of 10. */
    score: number | null;
}

/** A series with everything its screen shows, from GET /api/v1/series/{slug}. */
export interface SeriesDetail {
    series: SeriesCard;
    synopsis: string | null;
    /** The Wikipedia article the synopsis comes from, credited under CC BY-SA 4.0. */
    synopsis_url: string | null;
    tags: string[];
    cast: CharacterCard[];
    episodes: EpisodeLine[];
    entry: WatchlistEntry | null;
    /** Episode numbers whose discussion stays under the spoiler shield for this fan. */
    covered: number[];
}

/** A character in a cast list or rail. */
export interface CharacterCard {
    slug: string;
    name: string;
    name_native: string | null;
    kind: string | null;
    image_url: string | null;
}

/** A character with their facts, from GET /api/v1/characters/{slug}. */
export interface CharacterDetail extends CharacterCard {
    summary: string | null;
    biography: string | null;
    /** The Wikipedia article the biography comes from, credited under CC BY-SA 4.0. */
    biography_url: string | null;
    gender: string | null;
    affiliation: string | null;
    voices: string[];
    wikidata_url: string | null;
    series_count: number;
}

/** Today's featured series, with its synopsis and where that came from. */
export interface Featured {
    series: SeriesCard;
    synopsis: string | null;
    synopsis_url: string | null;
}

/** The home screen's shelves, from GET /api/v1/discover. */
export interface Discover {
    featured: Featured | null;
    continuing: { series: SeriesCard; progress: number }[];
    popular: SeriesCard[];
    airing: SeriesCard[];
    top_rated: SeriesCard[];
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
