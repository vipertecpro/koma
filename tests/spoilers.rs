use app::actions::spoilers::{Progress, is_covered};
use laravel::time::{Timestamp, ToSpan};

fn now() -> Timestamp {
    "2026-12-02T12:00:00Z".parse().unwrap()
}

fn aired(days_ago: i64) -> Option<Timestamp> {
    Some(now() - (days_ago * 24).hours())
}

#[test]
fn a_fresh_episode_is_covered_for_someone_who_has_not_seen_it() {
    assert!(is_covered(None, 3, aired(1), 30, now()));
    assert!(is_covered(
        Some(Progress {
            watched: 2,
            completed: false
        }),
        3,
        aired(1),
        30,
        now()
    ));
}

#[test]
fn watching_that_far_or_finishing_uncovers_it() {
    assert!(!is_covered(
        Some(Progress {
            watched: 3,
            completed: false
        }),
        3,
        aired(1),
        30,
        now()
    ));
    assert!(!is_covered(
        Some(Progress {
            watched: 0,
            completed: true
        }),
        3,
        aired(1),
        30,
        now()
    ));
}

#[test]
fn the_window_is_per_series() {
    assert!(is_covered(None, 1, aired(29), 30, now()));
    assert!(!is_covered(None, 1, aired(30), 30, now()));
    assert!(!is_covered(None, 1, aired(8), 7, now()));
}

#[test]
fn an_episode_that_has_not_aired_stays_covered() {
    assert!(is_covered(None, 1, None, 30, now()));
}
