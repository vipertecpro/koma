//! The spoiler shield's one rule, in one place. Posts (M3) and episode pages ask it the same
//! question: has this fan seen this episode yet?

use laravel::time::Timestamp;

/// How far a fan has got with a series, from their watchlist.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    pub watched: i32,
    pub completed: bool,
}

/// Whether something about `episode` should stay covered for this fan.
///
/// It's uncovered when they've watched that far, finished the series, or the episode aired
/// longer ago than the series' spoiler window (after a month, it's fair game).
pub fn is_covered(
    progress: Option<Progress>,
    episode: i32,
    aired_at: Option<Timestamp>,
    window_days: i32,
    now: Timestamp,
) -> bool {
    if let Some(progress) = progress
        && (progress.completed || progress.watched >= episode)
    {
        return false;
    }

    match aired_at {
        Some(aired) => now.as_second() - aired.as_second() < i64::from(window_days) * 86_400,
        None => true,
    }
}
