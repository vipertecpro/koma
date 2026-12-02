use std::collections::HashSet;

use app::seeders::fans::{DEMO_EMAIL, DEMO_HANDLE, Fan, Rng, slices, user_rows};

#[test]
fn the_same_seed_always_generates_the_same_fans() {
    let first = user_rows(0..500, &mut Rng::new(2026), "hash");
    let second = user_rows(0..500, &mut Rng::new(2026), "hash");
    let other = user_rows(0..500, &mut Rng::new(7), "hash");

    assert_eq!(first, second);
    assert_ne!(first, other);
}

#[test]
fn row_one_is_always_the_demo_account() {
    let demo = Fan::generate(1, &mut Rng::new(99));

    assert_eq!(demo.email, DEMO_EMAIL);
    assert_eq!(demo.handle, DEMO_HANDLE);
}

#[test]
fn every_generated_handle_is_unique_and_valid() {
    let mut rng = Rng::new(2026);
    let mut seen = HashSet::new();

    for id in 2..50_000 {
        let fan = Fan::generate(id, &mut rng);

        assert!(fan.handle.len() <= 30, "{} is too long", fan.handle);
        assert!(
            fan.handle
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.')
        );
        assert!(seen.insert(fan.handle), "duplicate handle for id {id}");
    }
}

#[test]
fn rows_are_valid_copy_text_with_ten_columns() {
    let rows = user_rows(0..100, &mut Rng::new(1), "hash");

    for line in rows.lines() {
        assert_eq!(line.split('\t').count(), 10, "bad row: {line}");
    }
}

#[test]
fn work_is_split_into_contiguous_slices_that_cover_every_id() {
    let parts = slices(1_000_003, 8);

    assert_eq!(parts.first().unwrap().start, 0);
    assert_eq!(parts.last().unwrap().end, 1_000_003);
    assert!(parts.windows(2).all(|pair| pair[0].end == pair[1].start));
    assert_eq!(slices(3, 8).len(), 3);
}

#[test]
fn follow_rows_never_repeat_a_pair_or_follow_yourself() {
    let rows = app::seeders::fans::follow_rows(0..2_000, 2_000, 20, &mut Rng::new(3));
    let mut seen = HashSet::new();

    for line in rows.lines() {
        let mut columns = line.split('\t');
        let follower: u64 = columns.next().unwrap().parse().unwrap();
        let followee: u64 = columns.next().unwrap().parse().unwrap();

        assert_ne!(follower, followee);
        assert!((1..=2_000).contains(&followee));
        assert!(
            seen.insert((follower, followee)),
            "duplicate pair {follower} -> {followee}"
        );
    }

    assert!(seen.len() > 30_000, "expected about 40,000 follows, got {}", seen.len());
}
