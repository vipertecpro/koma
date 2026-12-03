//! How often a signed-in fan may change things. Each limit is a named bucket keyed by the fan, so
//! the website and the app share it: a script can't follow, stamp or wish its way through the
//! catalogue from either side.

use laravel::http::middleware::Throttle;
use laravel::rate_limit::Limit;

/// Every request the app makes, as a backstop behind the limits below. It has to sit above what
/// one fan does by hand in a lively chat, where every message bucket counts here too: 30 sends,
/// 10 new conversations, 30 changes, 120 read positions and 30 typing signals make 220 a minute,
/// and the screens' own reads (the pulse, catch-ups, the inbox) add a few dozen more. At 300, the
/// named buckets refuse a runaway client first, and this one only catches a script spread across
/// many routes. Below that sum, one busy conversation would lock the fan out of the whole app.
pub fn api() -> Throttle {
    Throttle::per_minute(300).bucket("api")
}

pub fn follows() -> Throttle {
    Throttle::per_minute(30).and(Limit::per_day(500)).bucket("follows")
}

pub fn oshi() -> Throttle {
    Throttle::per_minute(10).bucket("oshi")
}

pub fn wishes() -> Throttle {
    Throttle::per_minute(30).bucket("wishes")
}

/// A pilgrim walks; a hundred places in a day is already a remarkable trip.
pub fn stamps() -> Throttle {
    Throttle::per_minute(10).and(Limit::per_day(100)).bucket("stamps")
}

/// Posting: a busy fan live-posting an episode stays well inside it; a spam script doesn't.
pub fn posts() -> Throttle {
    Throttle::per_minute(5).and(Limit::per_day(100)).bucket("posts")
}

/// Comments and replies: a lively thread is quick back-and-forth, but not sixty a minute.
pub fn comments() -> Throttle {
    Throttle::per_minute(12).and(Limit::per_day(500)).bucket("comments")
}

/// Deleting your own posts and comments, or comments under your post: tidying a thread is a few
/// a minute, not a script clearing hundreds.
pub fn deletions() -> Throttle {
    Throttle::per_minute(30).bucket("deletions")
}

/// The Desk's removals, restores, suspensions and bans. A moderator clearing a spam wave stays
/// inside it; a stolen staff session can't empty the site in a minute.
pub fn moderation() -> Throttle {
    Throttle::per_minute(60).and(Limit::per_day(1000)).bucket("moderation")
}

pub fn watchlist() -> Throttle {
    Throttle::per_minute(60).bucket("watchlist")
}

pub fn watched() -> Throttle {
    Throttle::per_minute(120).bucket("watched")
}

// Track C (community): clubs, pages, events and the market.

/// Starting a club: a handful a day is plenty, and a name-squatting script gets nowhere.
pub fn club_starts() -> Throttle {
    Throttle::per_minute(3).and(Limit::per_day(10)).bucket("club-starts")
}

/// Joining, leaving and running clubs: a busy moderator clearing a queue of requests stays inside it.
pub fn club_actions() -> Throttle {
    Throttle::per_minute(30).and(Limit::per_day(600)).bucket("club-actions")
}

/// Starting a page: a creator, a group and a spare, not a squatter's portfolio. The daily limit
/// leaves room for a few attempts that fail validation.
pub fn page_starts() -> Throttle {
    Throttle::per_minute(3).and(Limit::per_day(10)).bucket("page-starts")
}

/// Following pages and running them.
pub fn page_actions() -> Throttle {
    Throttle::per_minute(30).and(Limit::per_day(600)).bucket("page-actions")
}

/// Asking for verification: staff read every one, so a page can ask a few times a day at most.
pub fn page_verifications() -> Throttle {
    Throttle::per_hour(3)
        .and(Limit::per_day(5))
        .bucket("page-verifications")
}

/// Putting up an event: a few a day per fan.
pub fn event_starts() -> Throttle {
    Throttle::per_minute(3).and(Limit::per_day(10)).bucket("event-starts")
}

/// Answering events and running them.
pub fn event_actions() -> Throttle {
    Throttle::per_minute(30)
        .and(Limit::per_day(600))
        .bucket("event-actions")
}

/// Password, email and two-step changes: each checks something secret, so guesses stay slow.
pub fn account_changes() -> Throttle {
    Throttle::per_minute(6)
        .and(Limit::per_hour(30))
        .bucket("account-changes")
}

// track F: API parity. The website's guest and joining limits, named here so the API shares the
// same buckets: a guess or a resend counts once, whichever side it came from.

/// Joining, per address, since nobody is signed in yet.
pub fn join() -> Throttle {
    Throttle::per_minute(10).bucket("join")
}

/// Typing the emailed code. The code itself also dies after five wrong guesses
/// (`actions::verification`).
pub fn verify() -> Throttle {
    Throttle::per_minute(6).bucket("verify")
}

/// Asking for a new code: each one is an email, so a script can't flood an inbox.
pub fn verify_resend() -> Throttle {
    Throttle::per_minute(3).bucket("verify-resend")
}

/// Asking for a reset link, per address. The framework also skips a second link to one email
/// within a minute.
pub fn forgot() -> Throttle {
    Throttle::per_minute(4).bucket("forgot")
}

/// Setting a new password with a reset token.
pub fn password_resets() -> Throttle {
    Throttle::per_minute(6).bucket("password-resets")
}

/// Saving a profile or the welcome steps: each save may store two freshly redrawn pictures.
pub fn profile_changes() -> Throttle {
    Throttle::per_minute(10)
        .and(Limit::per_hour(60))
        .bucket("profile-changes")
}

// track D: messages
/// Sending messages: a quick back-and-forth stays well inside it; a script flooding a group doesn't.
pub fn messages() -> Throttle {
    Throttle::per_minute(30).and(Limit::per_day(2000)).bucket("messages")
}

/// Starting conversations and groups. Requests to people who don't follow you have their own,
/// tighter limit inside `actions::messages`.
pub fn conversations() -> Throttle {
    Throttle::per_minute(10)
        .and(Limit::per_day(100))
        .bucket("conversations")
}

/// Accepting, declining, renaming, timers, members and receipts.
pub fn conversation_changes() -> Throttle {
    Throttle::per_minute(30)
        .and(Limit::per_day(500))
        .bucket("conversation-changes")
}

/// Read positions, sent as messages scroll into view.
pub fn message_reads() -> Throttle {
    Throttle::per_minute(120).bucket("message-reads")
}

/// The page sends "typing" at most every few seconds while someone writes.
pub fn typing() -> Throttle {
    Throttle::per_minute(30).bucket("typing")
}

/// Signing a channel subscription, on the website's session route and the app's token route. A
/// page asks once per connection and again after each reconnect, so a flaky network stays well
/// inside it; a script asking for signatures in a loop doesn't.
pub fn channel_grants() -> Throttle {
    Throttle::per_minute(30).bucket("channel-grants")
}

// Track A: reads that cost real work (feed, search). Benchmarks raise them through
// KOMA_READS_PER_MINUTE, or one load-testing client would only measure the limiter.
fn reads_per_minute(default: u32) -> u32 {
    std::env::var("KOMA_READS_PER_MINUTE")
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

/// Scrolling home: a page every half second for a minute is a fast reader; a script walking a
/// feed in a loop is not.
pub fn feed() -> Throttle {
    Throttle::per_minute(reads_per_minute(120)).bucket("feed")
}

/// Reacting to posts and comments: a fan scrolling and reacting to everything they like stays
/// well inside it; a script reacting to every post on the site does not.
pub fn reactions() -> Throttle {
    Throttle::per_minute(60).and(Limit::per_day(2000)).bucket("reactions")
}

/// Saving and unsaving posts.
pub fn saves() -> Throttle {
    Throttle::per_minute(30).and(Limit::per_day(500)).bucket("saves")
}

/// Opening notifications and asking how many are unread: the app polls the count, so this is
/// sized for a poll every couple of seconds with room to spare.
pub fn notifications() -> Throttle {
    Throttle::per_minute(reads_per_minute(120)).bucket("notifications")
}

/// Marking notifications read, one or all.
pub fn notification_reads() -> Throttle {
    Throttle::per_minute(60)
        .and(Limit::per_day(2000))
        .bucket("notification-reads")
}

/// Searching, including the header's search-as-you-type. The website waits for a pause in typing
/// before it asks, so a fast typist sends a request every second or so, not one per key.
pub fn search() -> Throttle {
    Throttle::per_minute(reads_per_minute(120)).bucket("search")
}

/// The cards that open over series and character links. The website keeps each card it fetched,
/// so moving the pointer back and forth doesn't ask again.
pub fn previews() -> Throttle {
    Throttle::per_minute(reads_per_minute(120)).bucket("previews")
}

/// Switching kinds of notification on and off in Settings.
pub fn notification_settings() -> Throttle {
    Throttle::per_minute(30)
        .and(Limit::per_day(300))
        .bucket("notification-settings")
}

// Track B (safety).

/// Blocking, unblocking, muting and unmuting share one bucket: someone tidying who they see is a
/// few taps, not a script toggling thousands of rows.
pub fn blocks() -> Throttle {
    Throttle::per_minute(30).and(Limit::per_day(500)).bucket("blocks")
}

/// Reports: enough for someone tidying up after a pile-on, not enough to bury the queue.
pub fn reports() -> Throttle {
    Throttle::per_minute(10).and(Limit::per_day(50)).bucket("reports")
}

/// Adding and deleting word, link and spoiler rules: a few at a sitting, never a flood.
pub fn rules() -> Throttle {
    Throttle::per_minute(30).and(Limit::per_day(300)).bucket("rules")
}
