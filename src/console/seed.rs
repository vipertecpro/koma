use std::time::Instant;

use laravel::config::app::Environment;
use laravel::console::{Console, clap, command};

use crate::seeding::bonds;
use crate::seeding::bulk::{self, Keep};
use crate::seeding::catalogue;
use crate::seeding::comments;
use crate::seeding::fans::{self, Profile};
// track D: messages
use crate::seeding::messages;
use crate::seeding::posts;
// Track C (community)
use crate::seeding::community;

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
pub enum SeedProfile {
    /// 2,000 fans, for everyday work
    Dev,
    /// 1,000,000 fans, what the benchmarks use
    Showcase,
}

/// Replace the database's fans with generated ones, streamed in with Postgres COPY.
#[command("koma:seed")]
pub async fn seed(
    /// How much data to generate.
    #[arg(long, value_enum, default_value_t = SeedProfile::Dev)]
    profile: SeedProfile,
    /// Override the profile's number of fans.
    #[arg(long)]
    users: Option<u64>,
    /// Override the profile's average follows per fan.
    #[arg(long)]
    follows: Option<u64>,
    /// Parallel database connections.
    #[arg(long, default_value_t = 8)]
    workers: usize,
    /// The random seed. The same seed always produces the same rows.
    #[arg(long, default_value_t = 2026)]
    seed: u64,
    /// Keep the fans and follows already seeded; replace only the series and watchlists.
    #[arg(long)]
    catalogue_only: bool,
    /// Use the invented catalogue even when `koma:catalogue` has built the real one.
    #[arg(long)]
    invented: bool,
    console: &mut Console,
) -> laravel::Result<()> {
    // Seeding empties every account and leaves staff accounts with a password anyone can read in
    // this repository. It belongs on a developer's machine and in tests, never anywhere real.
    let environment = &laravel::config().app.env;
    if !matches!(environment, Environment::Local | Environment::Testing) {
        return Err(laravel::Error::msg(format!(
            "koma:seed replaces every account, so it only runs with APP_ENV=local or testing (this is {}).",
            environment.as_str()
        )));
    }

    let profile = match profile {
        SeedProfile::Dev => Profile::Dev,
        SeedProfile::Showcase => Profile::Showcase,
    };
    let total = match (catalogue_only, users) {
        (_, Some(users)) => users,
        (true, None) => seeded_fans().await?,
        (false, None) => profile.users(),
    };
    if !catalogue_only {
        seed_people(profile, total, follows, workers, seed, console).await?;
    }

    let started = Instant::now();
    let real = if invented { None } else { crate::catalogue::load() };
    console.info(match &real {
        Some(found) => format!(
            "Loading the real catalogue (anime-offline-database release {}).",
            found.release
        ),
        None => "Generating the invented catalogue. Run `koma:catalogue` first for the real one.".to_owned(),
    });
    let seeded = catalogue::seed_series(profile.series(), seed, real.as_ref()).await?;
    console.success(format!(
        "{} series, {} episodes, {} characters and {} real places in {:.2}s.",
        seeded.series,
        seeded.episodes,
        seeded.characters,
        seeded.places,
        started.elapsed().as_secs_f64()
    ));

    let started = Instant::now();
    let loaded = bulk::without_indexes(&[("watchlist_entries", Keep::Nothing)], async {
        let entries = catalogue::seed_watchlists(
            total,
            seeded.episodes_per_series,
            profile.watchlist_per_fan(),
            workers,
            seed,
        )
        .await?;
        let seconds = started.elapsed().as_secs_f64();
        console.success(format!(
            "{entries} watchlist entries in {seconds:.2}s ({:.0} rows/s), watcher counts updated.",
            entries as f64 / seconds.max(0.001)
        ));

        Ok(Instant::now())
    })
    .await?;
    console.success(format!(
        "Watchlist keys rebuilt in {:.2}s.",
        loaded.elapsed().as_secs_f64()
    ));

    let started = Instant::now();
    let bonded = bonds::seed(total, seed).await?;
    console.success(format!(
        "{} fans with a 推し, {} birthday wishes for today's birthdays and {} pilgrimage stamps in {:.2}s.",
        bonded.oshi,
        bonded.wishes,
        bonded.stamps,
        started.elapsed().as_secs_f64()
    ));

    let started = Instant::now();
    let posted = posts::seed(total, profile.posts_per_fan(), seed).await?;
    console.success(format!(
        "{} posts, {} of them spoilers and {} taken down by a moderator, in {:.2}s.",
        posted.posts,
        posted.spoilers,
        posted.removed,
        started.elapsed().as_secs_f64()
    ));

    let started = Instant::now();
    let talked = comments::seed(total, profile.comments_per_post(), seed).await?;
    console.success(format!(
        "{} comments and {} replies, {} taken down by a moderator, in {:.2}s.",
        talked.comments,
        talked.replies,
        talked.removed,
        started.elapsed().as_secs_f64()
    ));
    // track D: messages
    let started = Instant::now();
    let wrote = messages::seed(total, seed).await?;
    console.success(format!(
        "{} conversations ({} of them groups) with {} messages, in {:.2}s.",
        wrote.conversations,
        wrote.groups,
        wrote.messages,
        started.elapsed().as_secs_f64()
    ));
    vacuum("conversations, conversation_members, messages").await?;

    // Track A: tags read from the posts, reactions and saves.
    let started = Instant::now();
    let social = crate::seeding::social::seed(total, seed).await?;
    console.success(format!(
        "{} hashtags on {} posts, {} reactions and {} saved posts in {:.2}s.",
        social.tags,
        social.tagged,
        social.reactions,
        social.saves,
        started.elapsed().as_secs_f64()
    ));
    let started = Instant::now();
    let notified = crate::seeding::notifications::seed().await?;
    console.success(format!(
        "{} notification groups, {} unread, in {:.2}s.",
        notified.groups,
        notified.unread,
        started.elapsed().as_secs_f64()
    ));
    // Track B (safety): blocks and mutes, after the follows they end, then reports and decisions.
    let started = Instant::now();
    let guarded = crate::seeding::safety::seed(total, seed).await?;
    console.success(format!(
        "{} blocks, {} mutes, {} open reports, {} decisions and {} rules in {:.2}s.",
        guarded.blocks,
        guarded.mutes,
        guarded.reports,
        guarded.decisions,
        guarded.rules,
        started.elapsed().as_secs_f64()
    ));
    // End of track B.
    vacuum(
        "series, episodes, characters, character_series, watchlist_entries, places, place_stamps, users, posts, \
         comments, hashtags, post_hashtags, post_reactions, post_reaction_counts, comment_reactions, \
         comment_reaction_counts, saved_posts, notifications, notification_actors",
    )
    .await?;

    // Track C (community): friendships, clubs, pages, events and the market.
    let started = Instant::now();
    let community = community::seed(total, seed).await?;
    console.success(format!(
        "{} friendships, {} clubs ({} private) with {} members, {} join requests and {} posts, in {:.2}s.",
        community.friendships,
        community.clubs.clubs,
        community.clubs.private,
        community.clubs.members,
        community.clubs.requests,
        community.clubs.posts,
        started.elapsed().as_secs_f64()
    ));
    console.success(format!(
        "{} pages ({} verified, {} waiting for the badge) with {} follows and {} posts.",
        community.pages.pages,
        community.pages.verified,
        community.pages.waiting,
        community.pages.follows,
        community.pages.posts,
    ));
    vacuum("follows, users, clubs, club_members, club_requests, club_notices, posts").await?;
    console.success(format!(
        "{} events ({} full) with {} going and {} interested.",
        community.events.events, community.events.full, community.events.going, community.events.interested,
    ));
    vacuum("pages, page_managers, page_follows, page_verifications").await?;
    vacuum("events, event_rsvps").await?;

    Ok(())
}

/// Clears out the dead row versions the counter updates leave behind and refreshes the planner's
/// statistics, so benchmarks run against tidy tables.
async fn vacuum(tables: &'static str) -> laravel::Result<()> {
    laravel::db::default_connection_for::<laravel::db::sqlx::Postgres>()?
        .query(laravel::db::sqlx::AssertSqlSafe(format!("VACUUM (ANALYZE) {tables}")))
        .statement()
        .await?;

    Ok(())
}

/// Seeded fans have the ids 1 to N, so the count is the highest id to give a watchlist.
async fn seeded_fans() -> laravel::Result<u64> {
    let count = laravel::db::query!("SELECT count(*) FROM users")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);

    Ok(u64::try_from(count).unwrap_or(0))
}

async fn seed_people(
    profile: Profile,
    total: u64,
    follows: Option<u64>,
    workers: usize,
    seed: u64,
    console: &mut Console,
) -> laravel::Result<()> {
    // One bcrypt hash at cost 12 takes a fraction of a second; a million of them would take days...
    let hashing = Instant::now();
    let password = laravel::hash::make(fans::PASSWORD).await?.into_string();
    console.info(format!(
        "Hashed the shared password once in {} ms.",
        hashing.elapsed().as_millis()
    ));

    console.info(format!("Seeding {total} fans over {workers} connections..."));
    fans::clear().await?;
    let per_fan = follows.unwrap_or(profile.follows_per_fan());

    let loaded = bulk::without_indexes(&[("users", Keep::PrimaryKey), ("follows", Keep::Nothing)], async {
        let started = Instant::now();
        let report = fans::seed_users(total, workers, seed, &password).await?;
        let seconds = started.elapsed().as_secs_f64();
        fans::seed_staff().await?;
        console.success(format!(
            "{} fans in {seconds:.2}s ({:.0} rows/s, {} connections). Demo login: {} / {}",
            report.users,
            report.users as f64 / seconds.max(0.001),
            report.workers,
            fans::DEMO_EMAIL,
            fans::PASSWORD,
        ));

        console.info(format!("Following: about {per_fan} follows per fan..."));
        let started = Instant::now();
        let written = fans::seed_follows(total, per_fan, workers, seed).await?;
        let seconds = started.elapsed().as_secs_f64();
        console.success(format!(
            "{written} follows in {seconds:.2}s ({:.0} rows/s), counters updated.",
            written as f64 / seconds.max(0.001)
        ));

        Ok(Instant::now())
    })
    .await?;
    console.success(format!(
        "Indexes and keys on users and follows rebuilt in {:.2}s.",
        loaded.elapsed().as_secs_f64()
    ));
    vacuum("users, follows").await?;

    Ok(())
}
