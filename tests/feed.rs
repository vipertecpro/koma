mod support;

use app::actions::feed::{self, IDS, VISIBLE_AUTHOR};
use app::actions::watchlist::{self, Status};
use app::actions::{follows, posts};
use app::models::{Series, User};
use laravel::db;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

/// Writes a post directly, so a test controls exactly what it's about. Ids rise in call order.
async fn post(author: &User, about: Option<(&Series, Option<i32>)>, spoiler: bool) -> i64 {
    let user_id = author.id;
    let series_id = about.map(|(series, _)| series.id);
    let episode = about.and_then(|(_, episode)| episode);
    db::query!(
        "INSERT INTO posts (user_id, body, series_id, episode_number, spoiler, created_at, updated_at) \
         VALUES ({user_id}, 'A post', {series_id}, {episode}, {spoiler}, now(), now()) RETURNING id"
    )
    .scalar::<i64>()
    .await
    .unwrap()
    .unwrap()
}

async fn watch(fan: &User, series: &Series, status: Status, progress: i32) {
    watchlist::save(fan, series, status, progress, None).await.unwrap();
}

/// The ids on every page of a fan's feed, page by page.
async fn pages(fan: &User) -> Vec<Vec<i64>> {
    let mut pages = Vec::new();
    let mut before = None;
    loop {
        let page = feed::page(fan, before).await.unwrap();
        pages.push(page.posts.iter().map(|post| post.id).collect());
        match page.next {
            Some(next) => before = Some(next),
            None => return pages,
        }
    }
}

async fn ids(fan: &User) -> Vec<i64> {
    pages(fan).await.concat()
}

#[laravel::test]
async fn followed_fans_watched_series_and_my_own_posts_are_in_my_feed(_app: Application) {
    let me = User::factory().create().await.unwrap();
    let friend = User::factory().create().await.unwrap();
    let stranger = User::factory().create().await.unwrap();
    let series = support::series_with_episodes(3, Some(60)).await;
    follows::follow(&me, &friend).await.unwrap();
    watch(&me, &series, Status::Watching, 1).await;

    let by_friend = post(&friend, None, false).await;
    let about_series = post(&stranger, Some((&series, None)), false).await;
    let untagged = post(&stranger, None, false).await;
    let mine = post(&me, None, false).await;

    let feed = ids(&me).await;
    assert_eq!(feed, vec![mine, about_series, by_friend]);
    assert!(!feed.contains(&untagged));
}

#[laravel::test]
async fn a_post_that_arrives_two_ways_appears_once(_app: Application) {
    let me = User::factory().create().await.unwrap();
    let friend = User::factory().create().await.unwrap();
    let series = support::series_with_episodes(3, Some(60)).await;
    follows::follow(&me, &friend).await.unwrap();
    watch(&me, &series, Status::Watching, 3).await;

    let both = post(&friend, Some((&series, Some(2))), false).await;

    assert_eq!(ids(&me).await, vec![both]);
}

#[laravel::test]
async fn a_dropped_series_brings_nothing_unless_a_followed_fan_wrote_it(_app: Application) {
    let me = User::factory().create().await.unwrap();
    let friend = User::factory().create().await.unwrap();
    let stranger = User::factory().create().await.unwrap();
    let series = support::series_with_episodes(3, Some(60)).await;
    follows::follow(&me, &friend).await.unwrap();
    watch(&me, &series, Status::Dropped, 1).await;

    let by_stranger = post(&stranger, Some((&series, None)), false).await;
    let by_friend = post(&friend, Some((&series, None)), false).await;

    let feed = ids(&me).await;
    assert_eq!(feed, vec![by_friend]);
    assert!(!feed.contains(&by_stranger));

    // Planned series feed it too: only dropped is left out.
    watch(&me, &series, Status::Planned, 0).await;
    assert_eq!(ids(&me).await, vec![by_friend, by_stranger]);
}

#[laravel::test]
async fn following_unfollowing_and_the_watchlist_take_effect_on_the_next_read(_app: Application) {
    let me = User::factory().create().await.unwrap();
    let friend = User::factory().create().await.unwrap();
    let stranger = User::factory().create().await.unwrap();
    let series = support::series_with_episodes(3, Some(60)).await;

    // Posts from before the follow come in with it: there is no backfill to wait for.
    let old = post(&friend, None, false).await;
    let about = post(&stranger, Some((&series, None)), false).await;
    assert!(ids(&me).await.is_empty());

    follows::follow(&me, &friend).await.unwrap();
    watch(&me, &series, Status::Watching, 0).await;
    assert_eq!(ids(&me).await, vec![about, old]);

    follows::unfollow(&me, &friend).await.unwrap();
    watchlist::remove(&me, &series).await.unwrap();
    assert!(ids(&me).await.is_empty());
}

#[laravel::test]
async fn a_removed_post_is_in_nobodys_feed_until_it_is_restored(_app: Application) {
    let me = User::factory().create().await.unwrap();
    let friend = User::factory().create().await.unwrap();
    let moderator = User::factory().create().await.unwrap();
    follows::follow(&me, &friend).await.unwrap();

    let older = post(&friend, None, false).await;
    let removed = post(&friend, None, false).await;
    let newer = post(&friend, None, false).await;
    let model = app::models::Post::find(removed).await.unwrap().unwrap();
    posts::remove(&moderator, &model, "Spam").await.unwrap();

    assert_eq!(ids(&me).await, vec![newer, older]);
    // Its author still sees it on its own page and their profile, but not in their feed.
    assert_eq!(ids(&friend).await, vec![newer, older]);

    posts::restore(&model).await.unwrap();
    assert_eq!(ids(&me).await, vec![newer, removed, older]);
}

#[laravel::test]
async fn a_banned_authors_posts_leave_every_feed_until_the_ban_is_lifted(_app: Application) {
    let follower = User::factory().create().await.unwrap();
    let watcher = User::factory().create().await.unwrap();
    let mut author = User::factory().create().await.unwrap();
    let series = support::series_with_episodes(3, Some(60)).await;
    follows::follow(&follower, &author).await.unwrap();
    watch(&watcher, &series, Status::Watching, 3).await;
    let id = post(&author, Some((&series, None)), false).await;

    update!(author {
        banned_at: laravel::now()
    })
    .await
    .unwrap();
    assert!(ids(&follower).await.is_empty());
    assert!(ids(&watcher).await.is_empty());

    update!(author {
        banned_at: None::<laravel::time::Timestamp>
    })
    .await
    .unwrap();
    assert_eq!(ids(&follower).await, vec![id]);
    assert_eq!(ids(&watcher).await, vec![id]);
}

#[laravel::test]
async fn a_hidden_authors_newer_posts_never_hide_an_older_visible_one(_app: Application) {
    let me = User::factory().create().await.unwrap();
    let fan = User::factory().create().await.unwrap();
    let mut banned = User::factory().create().await.unwrap();
    let series = support::series_with_episodes(3, Some(60)).await;
    watch(&me, &series, Status::Watching, 3).await;

    let visible = post(&fan, Some((&series, None)), false).await;
    for _ in 0..25 {
        post(&banned, Some((&series, None)), false).await;
    }
    update!(banned {
        banned_at: laravel::now()
    })
    .await
    .unwrap();

    // If the check ran after each source's LIMIT, the 21 newest (all banned) would fill the
    // series' slots and the visible post would never be reached.
    assert_eq!(pages(&me).await, vec![vec![visible]]);
}

#[laravel::test]
async fn forty_five_posts_page_as_twenty_twenty_and_five(_app: Application) {
    let me = User::factory().create().await.unwrap();
    let friend = User::factory().create().await.unwrap();
    let series = support::series_with_episodes(3, Some(60)).await;
    let stranger = User::factory().create().await.unwrap();
    follows::follow(&me, &friend).await.unwrap();
    watch(&me, &series, Status::Watching, 3).await;

    let mut written = Vec::new();
    for index in 0..45 {
        written.push(match index % 3 {
            0 => post(&friend, None, false).await,
            1 => post(&stranger, Some((&series, None)), false).await,
            _ => post(&me, None, false).await,
        });
    }
    written.reverse();

    let pages = pages(&me).await;
    assert_eq!(pages.iter().map(Vec::len).collect::<Vec<_>>(), vec![20, 20, 5]);
    assert_eq!(pages.concat(), written, "every post once, newest first, none skipped");
}

#[laravel::test]
async fn a_marked_spoiler_beyond_my_progress_arrives_covered_until_i_watch_it(_app: Application) {
    let me = User::factory().create().await.unwrap();
    let friend = User::factory().create().await.unwrap();
    let series = support::series_with_episodes(4, Some(1)).await;
    follows::follow(&me, &friend).await.unwrap();
    watch(&me, &series, Status::Watching, 2).await;
    post(&friend, Some((&series, Some(3))), true).await;

    let page = feed::page(&me, None).await.unwrap();
    assert!(page.posts[0].covered);
    assert_eq!(page.posts[0].body, None);
    assert!(page.posts[0].pictures.is_empty());

    watchlist::mark_watched(&me, &series, 3).await.unwrap();
    let page = feed::page(&me, None).await.unwrap();
    assert!(!page.posts[0].covered);
    assert_eq!(page.posts[0].body.as_deref(), Some("A post"));
}

#[laravel::test]
async fn an_unmarked_post_about_an_unwatched_recent_episode_is_covered_only_in_the_feed(app: Application) {
    let me = User::factory().create().await.unwrap();
    let friend = User::factory().create().await.unwrap();
    let caught_up = User::factory().create().await.unwrap();
    let series = support::series_with_episodes(4, Some(1)).await;
    follows::follow(&me, &friend).await.unwrap();
    follows::follow(&caught_up, &friend).await.unwrap();
    watch(&me, &series, Status::Watching, 1).await;
    watch(&caught_up, &series, Status::Watching, 4).await;
    let id = post(&friend, Some((&series, Some(3))), false).await;

    let page = feed::page(&me, None).await.unwrap();
    assert_eq!(
        (page.posts[0].id, page.posts[0].covered, page.posts[0].spoiler),
        (id, true, false)
    );
    assert_eq!(page.posts[0].body, None);

    // The same post for someone who has watched it, and on its author's profile.
    assert!(!feed::page(&caught_up, None).await.unwrap().posts[0].covered);
    app.get(format!("/@{}", friend.handle))
        .acting_as(&me)
        .await
        .assert_inertia()
        .equals("posts.0.id", id)
        .equals("posts.0.covered", false);
}

#[laravel::test]
async fn my_own_spoilers_are_never_covered_for_me(_app: Application) {
    let me = User::factory().create().await.unwrap();
    let series = support::series_with_episodes(4, Some(1)).await;
    post(&me, Some((&series, Some(4))), true).await;
    post(&me, Some((&series, Some(3))), false).await;

    let page = feed::page(&me, None).await.unwrap();
    assert!(page.posts.iter().all(|post| !post.covered && post.body.is_some()));
}

#[laravel::test]
async fn the_statement_has_no_or_and_the_visible_author_check_in_both_branches(_app: Application) {
    assert!(!IDS.contains(" OR "), "an OR would cost the statement its cached plan");
    assert_eq!(IDS.matches(VISIBLE_AUTHOR).count(), 2);
}

#[laravel::test]
async fn home_shows_the_feed_and_a_scroll_request_skips_every_rail(app: Application) {
    let me = User::factory().create().await.unwrap();
    let friend = User::factory().create().await.unwrap();
    follows::follow(&me, &friend).await.unwrap();
    let mut written = Vec::new();
    for _ in 0..25 {
        written.push(post(&friend, None, false).await);
    }

    let page = app.get("/home").acting_as(&me).await.assert_inertia();
    page.component("Home")
        .has_count("feed.data", 20)
        .equals("feed.data.0.id", written[24])
        .has("suggestions")
        .has("continuing")
        .missing("featured")
        .missing("popular");
    let next = page.page().metadata.scroll_props["feed"].metadata.next_page.clone();
    assert_eq!(next, Some(json!(written[5].to_string())));

    // The next page, as <InfiniteScroll> asks for it: only `feed`, so no rail's query runs.
    app.get(format!("/home?before={}", written[5]))
        .acting_as(&me)
        .header("X-Inertia", "true")
        .header("X-Inertia-Version", page.page().version.as_str())
        .header("X-Inertia-Partial-Component", "Home")
        .header("X-Inertia-Partial-Data", "feed")
        .await
        .assert_inertia()
        .has_count("feed.data", 5)
        .equals("feed.data.0.id", written[4])
        .missing("oshi")
        .missing("continuing")
        .missing("born_today")
        .missing("suggestions");
}

#[laravel::test]
async fn odd_cursors_are_safe(app: Application) {
    let me = User::factory().create().await.unwrap();
    post(&me, None, false).await;

    for cursor in ["0", "-1"] {
        app.get(format!("/home?before={cursor}"))
            .acting_as(&me)
            .await
            .assert_inertia()
            .has_count("feed.data", 0);
    }
    app.get("/home?before=abc")
        .acting_as(&me)
        .await
        .assert_inertia()
        .has_count("feed.data", 1);
}

#[laravel::test]
async fn guests_and_fans_who_have_not_onboarded_never_reach_the_feed(app: Application) {
    app.get("/home").await.assert_redirect_to("/login");
    let fresh = User::factory().not_onboarded().create().await.unwrap();
    app.get("/home").acting_as(&fresh).await.assert_redirect_to("/welcome");
}

#[laravel::test]
async fn no_parameter_shows_another_fans_feed(app: Application) {
    let me = User::factory().create().await.unwrap();
    let other = User::factory().create().await.unwrap();
    let theirs = post(&other, None, false).await;
    let mine = post(&me, None, false).await;
    let token = app::actions::tokens::issue(&me, "phone").await.unwrap();

    for query in ["user", "viewer", "handle", "user_id"] {
        let value = match query {
            "handle" => other.handle.clone(),
            _ => other.id.to_string(),
        };
        app.get(format!("/home?{query}={value}"))
            .acting_as(&me)
            .await
            .assert_inertia()
            .has_count("feed.data", 1)
            .equals("feed.data.0.id", mine);
        app.get(format!("/api/v1/feed?{query}={value}"))
            .token(&token)
            .await
            .assert_ok()
            .assert_json_count_at("posts", 1)
            .assert_json_path("posts.0.id", mine)
            .assert_json_missing(json!({ "id": theirs }));
    }
}

#[laravel::test]
async fn reading_home_more_than_120_times_a_minute_is_refused(app: Application) {
    let me = User::factory().create().await.unwrap();
    let other = User::factory().create().await.unwrap();
    // The bucket refills two reads a second; stopping the clock keeps the count exact.
    app.freeze_time();

    for _ in 0..120 {
        app.get("/home").acting_as(&me).await.assert_ok();
    }
    app.get("/home").acting_as(&me).await.assert_status(429);
    app.get("/home").acting_as(&other).await.assert_ok();

    app.travel(1.minutes());
    app.get("/home").acting_as(&me).await.assert_ok();
}

#[laravel::test]
async fn the_app_reads_the_feed_with_a_token_and_nothing_private(app: Application) {
    let me = User::factory().create().await.unwrap();
    let friend = User::factory().create().await.unwrap();
    let series = support::series_with_episodes(4, Some(1)).await;
    follows::follow(&me, &friend).await.unwrap();
    watch(&me, &series, Status::Watching, 1).await;
    let mut written = Vec::new();
    for _ in 0..21 {
        written.push(post(&friend, None, false).await);
    }
    let covered = post(&friend, Some((&series, Some(3))), true).await;

    app.get("/api/v1/feed").await.assert_status(401);

    let token = app::actions::tokens::issue(&me, "phone").await.unwrap();
    let response = app.get("/api/v1/feed").token(&token).await;
    response
        .assert_ok()
        .assert_json_count_at("posts", 20)
        .assert_json_path("posts.0.id", covered)
        .assert_json_path("posts.0.covered", true)
        .assert_json_path("posts.0.body", json!(null))
        .assert_json_path("next", written[2]);
    let card = response.json()["posts"][0].clone();
    let mut keys: Vec<&str> = card.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "author",
            "body",
            "club",
            "comments_count",
            "covered",
            "episode",
            "id",
            "is_own",
            "my_reaction",
            "page",
            "pictures",
            "pictures_count",
            "posted_at",
            "reactions",
            "removed",
            "saved",
            "series",
            "spoiler"
        ]
    );
    let mut author: Vec<&str> = card["author"].as_object().unwrap().keys().map(String::as_str).collect();
    author.sort_unstable();
    assert_eq!(author, ["avatar_url", "handle", "name", "verified"]);

    app.get(format!("/api/v1/feed?before={}", written[2]))
        .token(&token)
        .await
        .assert_json_count_at("posts", 2)
        .assert_json_path("next", json!(null));

    app.delete("/api/v1/tokens/current")
        .token(&token)
        .await
        .assert_successful();
    app.get("/api/v1/feed").token(&token).await.assert_status(401);
}

#[laravel::test]
async fn a_fan_follows_at_most_two_thousand_others(app: Application) {
    let mut me = User::factory().create().await.unwrap();
    let next = User::factory().create().await.unwrap();
    update!(me { following_count: 2_000 }).await.unwrap();

    app.post(format!("/@{}/follow", next.handle))
        .acting_as(&me)
        .await
        .assert_invalid(&["follow"]);
    assert!(!follows::is_following(me.id, next.id).await.unwrap());
}

#[laravel::test]
async fn the_desk_shows_a_feeds_health_without_its_posts(app: Application) {
    let staff = User::factory().create().await.unwrap();
    support::grant(&staff, "support").await;
    let catalogue = User::factory().create().await.unwrap();
    support::grant(&catalogue, "catalogue").await;
    let fan = User::factory().create().await.unwrap();
    let friend = User::factory().create().await.unwrap();
    let series = support::series_with_episodes(3, Some(60)).await;
    let other = support::series_with_episodes(3, Some(60)).await;
    follows::follow(&fan, &friend).await.unwrap();
    watch(&fan, &series, Status::Watching, 1).await;
    watch(&fan, &other, Status::Dropped, 1).await;
    let id = post(&friend, None, false).await;
    let secret = "Words only the fan's feed holds";
    db::query!("UPDATE posts SET body = {secret} WHERE id = {id}")
        .update()
        .await
        .unwrap();

    let page = app
        .get(format!("/desk/people/{}", fan.id))
        .acting_as(&staff)
        .await
        .assert_inertia();
    page.missing("feed").deferred("default", &["feed"]);
    let loaded = page.load_deferred_props().await;
    loaded
        .equals("feed.following", 1)
        .equals("feed.watching", 1)
        .equals("feed.dropped", 1)
        .equals("feed.posts_7d", 1)
        .equals("feed.following_capped", false)
        .has("feed.query_ms")
        .has("feed.newest_at");
    assert!(!serde_json::to_string(loaded.page()).unwrap().contains(secret));

    app.get(format!("/desk/people/{}", fan.id))
        .acting_as(&friend)
        .await
        .assert_not_found();
    app.get(format!("/desk/people/{}", fan.id))
        .acting_as(&catalogue)
        .await
        .assert_status(403);
}

#[laravel::test]
async fn the_app_asks_whether_anything_is_new_and_learns_only_a_count(app: Application) {
    let me = User::factory().create().await.unwrap();
    let friend = User::factory().create().await.unwrap();
    let stranger = User::factory().create().await.unwrap();
    follows::follow(&me, &friend).await.unwrap();
    let seen = post(&friend, None, false).await;
    post(&stranger, None, false).await;

    app.get("/api/v1/feed/new").await.assert_status(401);
    let token = app::actions::tokens::issue(&me, "phone").await.unwrap();

    app.get(format!("/api/v1/feed/new?since={seen}"))
        .token(&token)
        .await
        .assert_ok()
        .assert_exact_json(json!({ "count": 0, "more": false, "newest": seen }));

    let mut newer = Vec::new();
    for _ in 0..3 {
        newer.push(post(&friend, None, false).await);
    }
    app.get(format!("/api/v1/feed/new?since={seen}"))
        .token(&token)
        .await
        .assert_exact_json(json!({ "count": 3, "more": false, "newest": newer[2] }));

    // An empty screen sends no cursor; past a page the count stops and says there is more.
    for _ in 0..20 {
        post(&friend, None, false).await;
    }
    app.get("/api/v1/feed/new")
        .token(&token)
        .await
        .assert_json_path("count", 20)
        .assert_json_path("more", true);

    // Naming another fan in the query changes nothing: the stranger hears about their own post.
    let theirs = app::actions::tokens::issue(&stranger, "phone").await.unwrap();
    app.get(format!("/api/v1/feed/new?since={seen}&user={}", me.id))
        .token(&theirs)
        .await
        .assert_json_path("count", 1);
    app.get("/api/v1/feed/new?since=abc")
        .token(&token)
        .await
        .assert_json_path("more", true);
}

#[laravel::test]
async fn a_suspended_fan_reads_no_feed_on_either_door(app: Application) {
    let fan = create!(User::factory() { suspended_until: laravel::now().timestamp() + 72.hours() })
        .await
        .unwrap();
    let token = app::actions::tokens::issue(&fan, "phone").await.unwrap();

    app.get("/home").acting_as(&fan).await.assert_redirect_to("/login");
    app.get("/api/v1/feed").token(&token).await.assert_status(401);
    app.get("/api/v1/feed/new").token(&token).await.assert_status(401);
}
