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

pub fn watchlist() -> Throttle {
    Throttle::per_minute(60).bucket("watchlist")
}

pub fn watched() -> Throttle {
    Throttle::per_minute(120).bucket("watched")
}

/// Password, email and two-step changes: each checks something secret, so guesses stay slow.
pub fn account_changes() -> Throttle {
    Throttle::per_minute(6)
        .and(Limit::per_hour(30))
        .bucket("account-changes")
}
