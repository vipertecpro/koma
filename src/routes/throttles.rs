//! How often a signed-in fan may change things. Each limit is a named bucket keyed by the fan, so
//! the website and the app share it: a script can't follow, stamp or wish its way through the
//! catalogue from either side.

use laravel::http::middleware::Throttle;
use laravel::rate_limit::Limit;

/// Every request the app makes, as a backstop behind the limits below.
pub fn api() -> Throttle {
    Throttle::per_minute(120).bucket("api")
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
