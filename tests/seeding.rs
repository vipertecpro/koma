use std::collections::HashSet;

use app::seeding::fans::{DEMO_EMAIL, DEMO_HANDLE, Fan, Rng, slices, user_rows};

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
    let rows = app::seeding::fans::follow_rows(0..2_000, 2_000, 20, &mut Rng::new(3));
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

#[test]
fn the_catalogue_is_deterministic_and_starts_with_starfall_academy() {
    use app::seeding::catalogue::SeriesSpec;

    let first = SeriesSpec::generate(1, 2026);
    assert_eq!(first.title, "Starfall Academy");
    assert_eq!(first.slug, "starfall-academy");
    assert_eq!(first.native, "星降り学園");
    assert_eq!((first.format, first.status, first.episodes), ("tv", "airing", 24));

    let opening_words: HashSet<String> = (1..=24)
        .map(|id| {
            SeriesSpec::generate(id, 2026)
                .title
                .split(' ')
                .next()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert_eq!(
        opening_words.len(),
        24,
        "the most popular series should not share a first word"
    );
    assert_eq!(
        SeriesSpec::generate(77, 2026).title,
        SeriesSpec::generate(77, 2026).title
    );

    let slugs: HashSet<String> = (1..=3_000).map(|id| SeriesSpec::generate(id, 2026).slug).collect();
    assert_eq!(slugs.len(), 3_000);

    let titles: HashSet<String> = (1..=3_000).map(|id| SeriesSpec::generate(id, 2026).title).collect();
    assert_eq!(titles.len(), 3_000, "every generated title is different");

    let newest_endings: HashSet<String> = (2_951..=3_000)
        .map(|id| {
            SeriesSpec::generate(id, 2026)
                .title
                .rsplit(' ')
                .next()
                .unwrap()
                .to_owned()
        })
        .collect();
    assert!(
        newest_endings.len() >= 4,
        "the newest series shouldn't all end the same way"
    );

    let titles: HashSet<&str> = (1..=30)
        .map(|number| app::seeding::catalogue::episode_title(1, number))
        .collect();
    assert_eq!(titles.len(), 30, "a series doesn't repeat an episode title");
}

#[test]
fn the_demo_account_gets_the_same_watchlist_every_time() {
    let episodes = vec![24, 12, 13, 1, 12, 25, 12, 10, 12, 1, 2, 24];
    let rows = app::seeding::catalogue::watchlist_rows(0..2, &episodes, 3, &mut Rng::new(5));
    let demo: Vec<&str> = rows.lines().filter(|line| line.starts_with("1\t")).collect();

    assert!(
        demo[0].starts_with("1\t1\twatching\t18\t"),
        "Starfall Academy is half-watched: {}",
        demo[0]
    );
    assert!(
        demo.iter().any(|line| line.starts_with("1\t4\tcompleted\t1\t")),
        "a one-episode watch counts as completed"
    );
    for line in &demo {
        let columns: Vec<&str> = line.split('\t').collect();
        let (series, progress): (usize, i32) = (columns[1].parse().unwrap(), columns[3].parse().unwrap());
        if matches!(columns[2], "paused" | "dropped") {
            assert!(
                progress < episodes[series - 1],
                "a dropped series stops short of the end: {line}"
            );
        }
    }
    for status in ["watching", "completed", "planned", "paused", "dropped"] {
        assert!(
            demo.iter().any(|line| line.contains(&format!("\t{status}\t"))),
            "{status} is on show"
        );
    }
}

#[test]
fn watchlist_rows_respect_each_series_episode_count() {
    let episodes = vec![12, 1, 24, 6];
    let rows = app::seeding::catalogue::watchlist_rows(0..500, &episodes, 3, &mut Rng::new(5));
    let mut pairs = HashSet::new();

    for line in rows.lines() {
        let columns: Vec<&str> = line.split('\t').collect();
        let series: usize = columns[1].parse().unwrap();
        let progress: i32 = columns[3].parse().unwrap();

        assert!(progress <= episodes[series - 1]);
        assert!(pairs.insert((columns[0].to_owned(), series)));
    }
}

async fn schema_of(table: &str) -> Vec<String> {
    let table = table.to_owned();
    let mut definitions: Vec<String> = laravel::db::query!(
        "SELECT pg_get_indexdef(indexrelid) FROM pg_index WHERE indrelid = {table}::regclass \
         UNION ALL SELECT conname || ' ' || pg_get_constraintdef(oid) FROM pg_constraint WHERE conrelid = {table}::regclass"
    )
    .select()
    .await
    .unwrap()
    .iter()
    .map(|row| row.try_get::<String>(0).unwrap())
    .collect();
    definitions.sort();
    definitions
}

#[laravel::test]
async fn bulk_loading_puts_back_every_index_and_key(_app: laravel::testing::prelude::Application) {
    use app::seeding::bulk::{Keep, without_indexes};

    let users = schema_of("users").await;
    let follows = schema_of("follows").await;

    let dropped = without_indexes(&[("users", Keep::PrimaryKey), ("follows", Keep::Nothing)], async {
        Ok((schema_of("users").await.len(), schema_of("follows").await.len()))
    })
    .await
    .unwrap();

    assert!(dropped.0 < users.len(), "users kept every index during the load");
    assert!(dropped.1 < follows.len(), "follows kept every index during the load");
    assert_eq!(schema_of("users").await, users);
    assert_eq!(schema_of("follows").await, follows);
}

/// The demo fan's feed, as (id, marked, covered, body) for each post on its first page.
async fn demo_feed() -> Vec<(i64, bool, bool, Option<String>)> {
    let demo = app::models::User::find(1).await.unwrap().unwrap();

    app::actions::feed::page(&demo, None)
        .await
        .unwrap()
        .posts
        .into_iter()
        .map(|post| (post.id, post.spoiler, post.covered, post.body))
        .collect()
}

/// What `koma:seed` does for the feed, small: fans, follows, the invented catalogue, watchlists
/// and posts. (The command ends with a `VACUUM`, which can't run inside a test's transaction.)
async fn seed_small() {
    use app::seeding::{catalogue, fans, posts};

    let password = laravel::hash::make(fans::PASSWORD).await.unwrap().into_string();
    fans::clear().await.unwrap();
    fans::seed_users(60, 1, 2026, &password).await.unwrap();
    fans::seed_staff().await.unwrap();
    fans::seed_follows(60, 20, 1, 2026).await.unwrap();
    let seeded = catalogue::seed_series(300, 2026, None).await.unwrap();
    catalogue::seed_watchlists(60, seeded.episodes_per_series, 6, 1, 2026)
        .await
        .unwrap();
    posts::seed(60, 3.0, 2026).await.unwrap();
}

#[laravel::test]
async fn the_demo_feed_is_the_same_every_time_and_shows_every_rule(_app: laravel::testing::prelude::Application) {
    seed_small().await;
    let first = demo_feed().await;
    seed_small().await;
    let second = demo_feed().await;

    assert_eq!(first.len(), 20);
    assert_eq!(first, second);
    // A marked spoiler and an unmarked post about Starfall Academy's next episode, both covered...
    assert!(first.iter().any(|(_, marked, covered, _)| *marked && *covered));
    assert!(
        first
            .iter()
            .any(|(_, marked, covered, body)| !marked && *covered && body.is_none())
    );
    // ...and a followed fan's post about the series the demo dropped, shown anyway.
    assert!(
        first
            .iter()
            .any(|(_, _, covered, body)| !covered && body.as_deref().is_some_and(|body| body.starts_with("Gave ")))
    );
}

/// Track A: what the demo fan sees of tags, reactions and saves, as plain numbers.
async fn social_summary() -> (i64, i64, i64, i64, Vec<i64>) {
    let count = |sql: &'static str| async move {
        laravel::db::default_connection_for::<laravel::db::sqlx::Postgres>()
            .unwrap()
            .query(sql)
            .scalar::<i64>()
            .await
            .unwrap()
            .unwrap_or(0)
    };
    let saved = app::actions::saved_posts::page(&app::models::User::find(1).await.unwrap().unwrap(), None)
        .await
        .unwrap()
        .posts
        .into_iter()
        .map(|post| post.id)
        .collect();

    (
        count("SELECT count(*) FROM hashtags").await,
        count("SELECT count(*) FROM post_hashtags").await,
        count("SELECT count(*) FROM post_reactions").await,
        count("SELECT sum(count)::bigint FROM post_reaction_counts").await,
        saved,
    )
}

#[laravel::test]
async fn tags_reactions_and_saves_are_the_same_every_time_and_counted_exactly(
    _app: laravel::testing::prelude::Application,
) {
    use app::seeding::{comments, social};

    seed_small().await;
    comments::seed(60, 2.0, 2026).await.unwrap();
    social::seed(60, 2026).await.unwrap();
    let first = social_summary().await;
    seed_small().await;
    comments::seed(60, 2.0, 2026).await.unwrap();
    social::seed(60, 2026).await.unwrap();
    let second = social_summary().await;

    assert_eq!(first, second);
    let (tags, tagged, reactions, counted, saved) = first;
    assert!(
        tags > 3 && tagged > 0,
        "templates carry tags: {tags} tags on {tagged} rows"
    );
    assert!(reactions > 0);
    assert_eq!(reactions, counted, "the kept counts match the reactions");
    assert!(!saved.is_empty() && saved.len() <= 6);

    // Nothing for koma:recount to fix.
    for statement in app::actions::reactions::RECOUNT {
        let fixed = laravel::db::default_connection_for::<laravel::db::sqlx::Postgres>()
            .unwrap()
            .query(statement)
            .scalar::<i64>()
            .await
            .unwrap();
        assert_eq!(fixed, Some(0));
    }
    let tags_fixed = laravel::db::default_connection_for::<laravel::db::sqlx::Postgres>()
        .unwrap()
        .query(app::actions::hashtags::RECOUNT)
        .update()
        .await
        .unwrap();
    assert_eq!(tags_fixed, 0);
}

// Track A: notifications grouped from the seeded activity.
#[laravel::test]
async fn notifications_are_grouped_from_the_seeded_activity_the_same_every_time(
    _app: laravel::testing::prelude::Application,
) {
    use app::seeding::{comments, social};

    let count = |sql: &'static str| async move {
        laravel::db::default_connection_for::<laravel::db::sqlx::Postgres>()
            .unwrap()
            .query(sql)
            .scalar::<i64>()
            .await
            .unwrap()
            .unwrap_or(0)
    };
    let summary = || async {
        vec![
            count("SELECT count(*) FROM notifications").await,
            count("SELECT count(*) FROM notifications WHERE read_at IS NULL").await,
            count("SELECT count(*) FROM notification_actors").await,
            count(
                "SELECT count(*) FROM (SELECT user_id, group_key FROM notifications WHERE read_at IS NULL \
                 GROUP BY user_id, group_key HAVING count(*) > 1) twice",
            )
            .await,
        ]
    };

    seed_small().await;
    comments::seed(60, 2.0, 2026).await.unwrap();
    social::seed(60, 2026).await.unwrap();
    app::seeding::notifications::seed().await.unwrap();
    let first = summary().await;
    seed_small().await;
    comments::seed(60, 2.0, 2026).await.unwrap();
    social::seed(60, 2026).await.unwrap();
    app::seeding::notifications::seed().await.unwrap();
    let second = summary().await;

    assert_eq!(first, second);
    assert!(first[0] > 0 && first[1] > 0, "some groups, some unread: {first:?}");
    assert!(first[2] >= first[0], "every group has someone in it");
    assert_eq!(first[3], 0, "one open group per key, as notify keeps it");
}
