/** Props every page receives from HandleInertiaRequests::share. */
export interface SharedProps {
    status: string | null;
    /** Inside the app, where the scanner, location and Face ID / fingerprint answer. */
    native: boolean;
    /** The web app's address, which a fan card's QR code points at. */
    koma_url: string;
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
    /** Real places the story is set in, from Wikidata. */
    places: PlaceLine[];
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
    oshi: OshiCard | null;
    /** Characters whose birthday it is today, in Japan. */
    born_today: CharacterSpotlight[];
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

/** The series a character is best known from, which gives them their colour. */
export interface SeriesBrief {
    slug: string;
    title: string;
    title_native: string | null;
    theme_colour: string | null;
    cover_url: string | null;
}

/** A character away from their series' page: a birthday, a fan's 推し. */
export interface CharacterSpotlight extends CharacterCard {
    series: SeriesBrief | null;
    /** "7 December". */
    birthday: string | null;
    oshi_count: number;
}

export interface Birthday {
    label: string;
    month: number;
    day: number;
    today: boolean;
    days_until: number;
}

/** What ties fans to a character. `wishes` is only there on their birthday. */
export interface Bonds {
    birthday: Birthday | null;
    oshi_count: number;
    is_oshi: boolean;
    oshi_since: string | null;
    wishes: { count: number; mine: boolean } | null;
}

/** The fan's 推し, for the top of Home. */
export interface OshiCard {
    character: CharacterSpotlight;
    since: string | null;
    birthday: Birthday | null;
    wished: boolean;
}

/** A real place a story is set in. */
export interface PlaceLine {
    id: number;
    name: string;
    name_native: string | null;
    latitude: number;
    longitude: number;
    stamps_count: number;
    stamped: boolean;
}
export interface PostPicture {
    url: string;
    width: number;
    height: number;
    alt: string;
    colour: string;
}

/** A post as Koma sends it. Covered posts arrive without their text or pictures. */
export interface Post {
    id: number;
    author: { name: string; handle: string; avatar_url: string | null; verified: boolean };
    body: string | null;
    pictures: PostPicture[];
    pictures_count: number;
    series: { slug: string; title: string; theme_colour: string | null } | null;
    episode: number | null;
    spoiler: boolean;
    covered: boolean;
    posted_at: string;
    is_own: boolean;
    removed: { at: string; reason: string | null } | null;
}
