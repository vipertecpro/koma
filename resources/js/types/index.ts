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
    /** Track C (community): the club it was posted in. */
    club?: { slug: string; name: string; private: boolean } | null;
    /** Track C (community): the page it was posted as. */
    page?: { slug: string; name: string; verified: boolean } | null;
    episode: number | null;
    spoiler: boolean;
    covered: boolean;
    posted_at: string;
    is_own: boolean;
    /** `held`: Koma's rules hold it for a moderator (track B), rather than staff removing it. */
    removed: { at: string; reason: string | null; held: boolean } | null;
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
    /** `held`: Koma's rules hold it for a moderator (track B), rather than staff removing it. */
    removed: { at: string; reason: string | null; held: boolean } | null;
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
export type NotificationKind =
    | 'follow'
    | 'reaction'
    | 'comment'
    | 'reply'
    | 'mention'
    | 'oshi_birthday'
    | 'message'
    | 'group_added'
    // Track C: news about a club, a page or an event. Never has an actor; `summary` is the line.
    | 'club'
    | 'page'
    | 'event';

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
    /** Message notifications: the conversation, whether it's a group, and whether it's still a request. */
    conversation: { id: number; group: boolean; request: boolean } | null;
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

// Track B (safety).

/** What can be reported and decided. A message is never removed, only its author warned or worse. */
export type ReportedKind = 'post' | 'comment' | 'user' | 'message';

/** How the reader stands with someone whose profile they're on. */
export interface Relation {
    blocking: boolean;
    muting: boolean;
}

/** Someone on Settings → Safety's lists. */
export interface ListedPerson {
    id: number;
    name: string;
    handle: string;
    avatar_url: string | null;
    since: string;
}

/** One of your own reports, as Settings → Safety lists it: never who decided. */
export interface MyReport {
    id: number;
    target_type: ReportedKind;
    reason: string;
    about: string | null;
    status: 'open' | 'closed';
    filed: string;
    /** Once decided: never which sanction, never who. */
    outcome: 'removed' | 'action' | 'no_action' | null;
    decided: string | null;
}

/** One thing waiting in the Proof desk: every open report about it, grouped. */
export interface QueuedReport {
    target_type: ReportedKind;
    target_id: number;
    target_user_id: number;
    handle: string;
    name: string;
    reports: number;
    reasons: string[];
    urgent: boolean;
    excerpt: string | null;
    /** Where to see it in place; null once its author deleted it. */
    link: string | null;
    gone: boolean;
    first_reported: string;
    /** Whether the viewer outranks the fan it's about, and so may decide it. */
    decidable: boolean;
    /** Held by Koma's rules: hidden from everyone but its author until it's decided. */
    held: boolean;
}

export type Outcome = 'dismissed' | 'removed' | 'warned' | 'suspended' | 'banned';

/** A decision in a fan's history on the Proof desk. Only staff see `by`. */
export interface PastDecision {
    id: number;
    target_type: ReportedKind;
    target_id: number;
    outcome: Outcome;
    reason: string;
    days: number | null;
    decided: string;
    by: string | null;
    reversed: boolean;
}

/** An open report on the Proof desk's case page: what and why, never who. */
export interface CaseReport {
    id: number;
    reason: string;
    note: string | null;
    excerpt: string | null;
    /** Filed by Koma's rules when they held it; the note names the rule. */
    held: boolean;
    filed: string;
}

/** Everything the Proof desk shows about one reported thing. */
export interface ProofCase {
    target_type: ReportedKind;
    target_id: number;
    person: { id: number; handle: string; name: string; standing: 'active' | 'suspended' | 'banned' };
    content: string | null;
    pictures: number;
    removed: boolean;
    /** Held by the rules: dismissing or warning puts it up. */
    held: boolean;
    gone: boolean;
    link: string | null;
    reports: CaseReport[];
    latest: PastDecision | null;
    history: PastDecision[];
    open_about_person: number;
    decidable: boolean;
    why_not: string | null;
    can_moderate_people: boolean;
}

/** A decision about your own things, as Settings → Safety lists it: never who decided. */
export interface MyDecision {
    id: number;
    target_type: ReportedKind;
    target_id: number;
    outcome: Exclude<Outcome, 'dismissed'>;
    reason: string;
    days: number | null;
    decided: string;
    reversed: boolean;
    excerpt: string | null;
    link: string | null;
}

/** A word, link or spoiler rule on The Desk's rules page (track B). */
export interface Rule {
    id: number;
    kind: 'word' | 'link' | 'spoiler';
    pattern: string;
    action: 'refuse' | 'hold';
    note: string | null;
    created_by: string | null;
    created: string;
    holds: number;
    waiting: number;
}
