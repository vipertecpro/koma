import type { ReactionKind, RealtimeConfig } from '@koma/ui';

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
    /** Browse's menu, sent once per visit. */
    browse?: BrowseMenu;
    /** track D: where signed-in pages open their realtime connection; null while realtime is off. */
    realtime?: RealtimeConfig | null;
    /** track D: what the signed-in fan has unread in messages, for the badge in the header. */
    messages_unread?: { inbox: number; requests: number } | null;
    /** Track A: unread notifications, capped at 100; null for guests. */
    unread?: number | null;
    [key: string]: unknown;
}

export interface BrowseOption {
    value: string;
    label: string;
    hint?: string;
}

export interface BrowseMenu {
    lists: { label: string; query: Partial<Record<keyof BrowseFilters, string>> }[];
    formats: BrowseOption[];
    origins: BrowseOption[];
    statuses: BrowseOption[];
    genres: string[];
}

/** The filters a Browse list was drawn with; anything the menu doesn't offer is already dropped. */
export interface BrowseFilters {
    sort: 'popular' | 'newest' | 'added' | 'title';
    genre: string | null;
    format: SeriesCard['format'] | null;
    status: SeriesCard['status'] | null;
    origin: 'jp' | 'cn' | 'kr' | null;
    letter: string | null;
    q: string | null;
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
    title_romaji: string | null;
    cover_url: string | null;
    theme_colour: string | null;
    score: number | null;
    country: 'JP' | 'CN' | 'KR';
}

export interface CharacterCard {
    slug: string;
    name: string;
    name_native: string | null;
    kind: string | null;
    image_url: string | null;
}

export interface CharacterDetail extends CharacterCard {
    summary: string | null;
    biography: string | null;
    biography_url: string | null;
    gender: string | null;
    affiliation: string | null;
    voices: string[];
    wikidata_url: string | null;
    series_count: number;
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

export interface OshiCard {
    character: CharacterSpotlight;
    since: string | null;
    birthday: Birthday | null;
    wished: boolean;
}

/** A real place a story is set in, from Wikidata. */
export interface PlaceLine {
    id: number;
    name: string;
    name_native: string | null;
    latitude: number;
    longitude: number;
    stamps_count: number;
    stamped: boolean;
}

/** A series picked for a page's hero, with the synopsis and where it came from. */
export interface Featured {
    series: SeriesCard;
    synopsis: string | null;
    synopsis_url: string | null;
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

export interface PostPicture {
    url: string;
    width: number;
    height: number;
    alt: string;
    colour: string;
}

/** A post as Koma sends it. Covered posts arrive without their text or pictures. */
/** How many fans reacted one way (track A). */
export interface ReactionTally {
    kind: ReactionKind;
    count: number;
}

export interface Post {
    id: number;
    author: { name: string; handle: string; avatar_url: string | null; verified: boolean };
    body: string | null;
    pictures: PostPicture[];
    pictures_count: number;
    comments_count: number;
    /** Track A: reactions, most used first, the reader's own, and whether the reader saved it. */
    reactions: ReactionTally[];
    my_reaction: ReactionKind | null;
    saved: boolean;
    series: { slug: string; title: string; theme_colour: string | null } | null;
    episode: number | null;
    spoiler: boolean;
    covered: boolean;
    posted_at: string;
    is_own: boolean;
    removed: { at: string; reason: string | null } | null;
}

export interface Comment {
    id: number;
    post_id: number;
    parent_id: number | null;
    author: Post['author'];
    /** Null while covered by the spoiler shield: the server didn't send it. */
    body: string | null;
    spoiler: boolean;
    covered: boolean;
    posted_at: string;
    is_own: boolean;
    can_delete: boolean;
    removed: { at: string; reason: string | null } | null;
    replies_count: number;
    reactions: ReactionTally[];
    my_reaction: ReactionKind | null;
    replies: Comment[];
    replies_next: number | null;
}

/** A page of a post's comments, newest first. */
export interface Discussion {
    comments: Comment[];
    next: number | null;
}

/** A page of one thread's replies, oldest first. */
export interface Replies {
    thread: number;
    replies: Comment[];
    next: number | null;
}

// Track A: notifications (docs/14).
export type NotificationKind = 'follow' | 'reaction' | 'comment' | 'reply' | 'mention' | 'oshi_birthday';

export interface AppNotification {
    id: number;
    kind: NotificationKind;
    read: boolean;
    at: string;
    actor: Post['author'] | null;
    others: number;
    summary: string;
    /** The fan's own words the group is about; never someone else's. */
    excerpt: string | null;
    post_id: number | null;
    comment_id: number | null;
    character: { slug: string; name: string; image_url: string | null } | null;
    url: string;
}

export interface NotificationSetting {
    kind: NotificationKind;
    enabled: boolean;
}

// Track A: search, explore and previews (docs/15).
export type SearchKind = 'all' | 'series' | 'characters' | 'fans' | 'tags';

export interface SearchGroup<T> {
    items: T[];
    more: boolean;
}

export interface CharacterHit {
    slug: string;
    name: string;
    name_native: string | null;
    image_url: string | null;
    /** The most-watched series they appear in. */
    series: string | null;
}

export interface FanHit {
    name: string;
    handle: string;
    avatar_url: string | null;
    verified: boolean;
    followers_count: number;
}

export interface TagHit {
    name: string;
    posts_count: number;
}

export interface SearchResults {
    q: string;
    kind: SearchKind;
    page: number;
    series: SearchGroup<SeriesCard>;
    characters: SearchGroup<CharacterHit>;
    fans: SearchGroup<FanHit>;
    tags: SearchGroup<TagHit>;
}

export interface Explore {
    trending: { name: string; posts: number }[];
    active: { series: SeriesCard; posts: number; fans: number }[];
    loved: { character: CharacterCard; fans: number }[];
}

export interface SeriesPreview {
    series: SeriesCard;
    tags: string[];
    watchlist: string | null;
}

export interface CharacterPreview {
    character: CharacterCard;
    series: { slug: string; title: string } | null;
    birthday: [number, number] | null;
    fans: number;
    mine: boolean;
}
