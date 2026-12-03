//! What fans have posted. Most posts are about an episode, some about a whole series and a few
//! about nothing in the catalogue. A third of the episode posts are marked as spoilers, so the
//! shield has something to cover. Text only: seeded posts never carry pictures, since nothing
//! generated here could be one we have the right to show.
//!
//! Activity is skewed the way it is on real networks: most fans never post, a few post a lot,
//! and the best-watched series get most of the talk.

use std::fmt::Write as _;

use laravel::db::{self, sqlx::Postgres};

use super::fans::{Rng, STAFF};

pub struct Report {
    pub posts: u64,
    pub spoilers: u64,
    pub removed: u64,
}

/// Reactions to one episode. `{title}` and `{ep}` are filled in from the catalogue.
const EPISODE: &[&str] = &[
    "Episode {ep} of {title} had me yelling at my screen. That last five minutes!",
    "{title} episode {ep}: the soundtrack in the final scene did all the heavy lifting.",
    "Rewatched {title} episode {ep} and caught so many hints I missed the first time.",
    "The animation in {title} episode {ep} is on another level. Whoever storyboarded that fight deserves a raise. #sakuga",
    "Can we talk about the quiet scene halfway through {title} episode {ep}? Best writing in the show so far.",
    "{title} episode {ep} was a breather episode and honestly I needed it.",
    "Watched {title} episode {ep} with my little brother. He's hooked now. Mission accomplished.",
    "The colour palette in {title} episode {ep}. Every frame could be a wallpaper. #animeaesthetic",
    "{title} episode {ep} made me cry on the train. No regrets.",
    "That cold open in {title} episode {ep}! I had to pause and walk around the room.",
];

/// Episode posts that give something away, so they go out marked as spoilers.
const EPISODE_SPOILER: &[&str] = &[
    "I did not expect {title} to go there in episode {ep}. Still processing that ending.",
    "Theory after {title} episode {ep}: the opening song has been telling us the ending all along. #theory",
    "So the mentor knew the whole time?! {title} episode {ep} just rewrote the first half of the series.",
    "{title} episode {ep}: that betrayal was set up from the very first episode and I fell for it completely.",
    "The letter at the end of {title} episode {ep} changes everything we thought we knew.",
    "Nobody talk to me about the final shot of {title} episode {ep}. I am not okay.",
];

/// About a series or film as a whole. Worded to fit both.
const SERIES: &[&str] = &[
    "Starting {title} tonight because three friends would not stop talking about it. #今期アニメ",
    "{title} gets better every time I watch it.",
    "The music in {title} has been stuck in my head all week.",
    "Hot take: {title} is even better on a rewatch. #rewatch",
    "My comfort watch is {title}. What's yours? #comfortanime",
    "Finally added {title} to my list. Was it worth the hype for you?",
    "Showed {title} to a friend who swore they didn't like anime. They do now.",
];

/// About a series or film, giving away how it ends.
const SERIES_SPOILER: &[&str] = &[
    "Just finished {title}. That ending was perfect and I will not be taking questions.",
    "Still thinking about who made it to the end of {title}. No mercy at all.",
];

/// Not about anything in the catalogue.
const GENERAL: &[&str] = &[
    "Finally caught up on my watchlist. What should I start next?",
    "Weekend plan: tea, blanket, three episodes of something new. #weekendwatch",
    "Anyone else keep a notebook of favourite lines from shows? #推し活",
    "Hi everyone! Mostly here to keep track of what I'm watching.",
    "Opening songs I can't skip, part one of many. #animeop #アニソン",
    "Rewatching an old favourite tonight instead of starting anything new. Sometimes you need that.",
];

/// The demo fan's own posts, about shows on their watchlist, so their profile isn't empty.
const DEMO: &[(&str, bool, i32)] = &[
    (
        "Caught up on {title} again. Episode {ep} is still the one I'd show a friend first. #rewatch",
        false,
        3,
    ),
    (
        "Episode {ep} of {title}: I called that twist three weeks ago and nobody believed me.",
        true,
        30,
    ),
    (
        "{title} episode {ep} has the best soundtrack moment of the year. Headphones on for this one.",
        false,
        75,
    ),
];

/// Four posts by the first fans the demo account follows, so its home feed shows every rule on the
/// first screen (docs/12): an open post about the latest episode it has seen; a marked spoiler and
/// an unmarked post about the next episode, covered while that episode is recent; and a post about
/// the series it dropped, shown anyway because it follows the author. Each row is a body, which of
/// the demo's shows it is about, whether it is marked, and how many minutes ago it was posted.
const FEED: &[(&str, &str, bool, i32)] = &[
    (
        "Rewatched episode {ep} of {title} with the sound up. The last five minutes still get me.",
        "seen",
        false,
        52,
    ),
    (
        "{title} episode {ep}: so the letter was never meant for her. Everything before it reads differently now.",
        "next",
        true,
        33,
    ),
    (
        "Episode {ep} of {title} just turned the whole season around. Nobody warned me about the ending!",
        "next",
        false,
        19,
    ),
    (
        "Gave {title} another go after everyone wrote it off. The second half earns it, honestly.",
        "dropped",
        false,
        7,
    ),
];

const REMOVAL_REASONS: [&str; 3] = [
    "Unmarked spoiler for a recent episode.",
    "Links to an unofficial streaming site.",
    "Off-topic and repeated across several threads.",
];

/// Seeds an average of `per_fan` posts for each of fans 1 to `users`, spread over the last four
/// months, then has the moderator take down about one in two hundred.
pub async fn seed(users: u64, per_fan: f64, seed: u64) -> laravel::Result<Report> {
    let connection = db::default_connection_for::<Postgres>()?;
    connection
        // Track A's tables hang off posts and comments; social::seed fills them again afterwards.
        .query(
            "TRUNCATE posts, post_images, comments, post_hashtags, hashtags, post_reactions, post_reaction_counts, \
             comment_reactions, comment_reaction_counts, saved_posts, notifications, notification_actors \
             RESTART IDENTITY",
        )
        .statement()
        .await?;

    // Ranked by how many fans watch them: the best-watched series get talked about most.
    #[derive(db::FromRow)]
    struct Show {
        id: i64,
        episodes: i32,
    }
    let shows = db::query!(
        "SELECT s.id, coalesce(max(e.number), 0)::int AS episodes FROM series s \
         LEFT JOIN episodes e ON e.series_id = s.id GROUP BY s.id ORDER BY s.watchers_count DESC, s.id"
    )
    .select_as::<Show>()
    .await?;

    let (first_episode, first_spoiler) = (0, EPISODE.len());
    let first_series = first_spoiler + EPISODE_SPOILER.len();
    let first_series_spoiler = first_series + SERIES.len();
    let first_general = first_series_spoiler + SERIES_SPOILER.len();
    let first_demo = first_general + GENERAL.len();
    let first_feed = first_demo + DEMO.len();
    let mut templates = String::new();
    for (id, body) in EPISODE
        .iter()
        .chain(EPISODE_SPOILER)
        .chain(SERIES)
        .chain(SERIES_SPOILER)
        .chain(GENERAL)
        .chain(DEMO.iter().map(|(body, _, _)| body))
        .chain(FEED.iter().map(|(body, _, _, _)| body))
        .enumerate()
    {
        let _ = writeln!(templates, "{id}\t{body}");
    }

    let mut rng = Rng::new(seed ^ 0x9057_5EED);
    let mut rows = String::new();
    for user in 1..=users {
        let posts = (per_fan * 4.0 * unit(&mut rng).powi(3)).round() as u64;
        for _ in 0..posts {
            // Newer posts are likelier: a network that's alive has more from this week than March.
            let seconds_ago = (unit(&mut rng).powi(2) * 120.0 * 86_400.0) as i64 + 60;
            let kind = unit(&mut rng);
            let show = match shows.is_empty() {
                true => None,
                false => Some(&shows[skewed(&mut rng, shows.len() as u64, 1.8) as usize - 1]),
            };

            let _ = match show {
                // A film's only episode is the film: talk about it as a whole.
                Some(show) if kind < 0.6 && show.episodes > 1 => {
                    let episode = 1 + rng.below(show.episodes as u64);
                    let spoiler = rng.chance(0.35);
                    let template = match spoiler {
                        true => first_spoiler + rng.below(EPISODE_SPOILER.len() as u64) as usize,
                        false => first_episode + rng.below(EPISODE.len() as u64) as usize,
                    };
                    writeln!(
                        rows,
                        "{user}\t{template}\t{}\t{episode}\t{spoiler}\t{seconds_ago}",
                        show.id
                    )
                }
                Some(show) if kind < 0.85 => {
                    let spoiler = rng.chance(0.15);
                    let template = match spoiler {
                        true => first_series_spoiler + rng.below(SERIES_SPOILER.len() as u64) as usize,
                        false => first_series + rng.below(SERIES.len() as u64) as usize,
                    };
                    writeln!(rows, "{user}\t{template}\t{}\t\\N\t{spoiler}\t{seconds_ago}", show.id)
                }
                _ => {
                    let template = first_general + rng.below(GENERAL.len() as u64) as usize;
                    writeln!(rows, "{user}\t{template}\t\\N\t\\N\tfalse\t{seconds_ago}")
                }
            };
        }
    }

    let mut native = connection.acquire().await?;
    for (statement, data) in [
        (
            "CREATE TEMP TABLE seeded_templates (id int, body text) ON COMMIT PRESERVE ROWS",
            None,
        ),
        ("COPY seeded_templates FROM STDIN", Some(&templates)),
        (
            "CREATE TEMP TABLE seeded_posts (user_id bigint, template int, series_id bigint, episode int, \
             spoiler bool, seconds_ago bigint) ON COMMIT PRESERVE ROWS",
            None,
        ),
        ("COPY seeded_posts FROM STDIN", Some(&rows)),
    ] {
        match data {
            Some(rows) => {
                let mut copy = native.copy_in_raw(statement).await?;
                copy.send(rows.as_bytes()).await?;
                copy.finish().await?;
            }
            None => {
                db::sqlx::query(statement).execute(&mut *native).await?;
            }
        }
    }

    // The demo fan writes about the latest episode they've seen of shows on their own list.
    let demo = DEMO
        .iter()
        .enumerate()
        .map(|(index, (_, spoiler, hours))| {
            format!("({}, {}, {spoiler}, {})", index + 1, first_demo + index, hours * 3600)
        })
        .collect::<Vec<_>>()
        .join(", ");
    let demo = format!(
        "INSERT INTO seeded_posts (user_id, template, series_id, episode, spoiler, seconds_ago) \
         SELECT 1, t.template, picks.series_id, picks.progress, t.spoiler, t.seconds_ago FROM ( \
             SELECT w.series_id, w.progress, row_number() OVER (ORDER BY w.updated_at DESC, w.series_id) AS n \
             FROM watchlist_entries w JOIN episodes e ON e.series_id = w.series_id AND e.number = w.progress \
             JOIN series s ON s.id = w.series_id \
             WHERE w.user_id = 1 AND w.progress > 0 AND s.episodes_count > 1) AS picks \
         JOIN (VALUES {demo}) AS t(n, template, spoiler, seconds_ago) ON t.n = picks.n"
    );

    // The demo's feed: one row per followed fan, lowest ids first. "next" prefers the show whose
    // next episode aired most recently, so the shield has something to cover when one is airing.
    let feed = FEED
        .iter()
        .enumerate()
        .map(|(index, (_, pick, spoiler, minutes))| {
            format!(
                "({}, {}, '{pick}', {spoiler}, {})",
                index + 1,
                first_feed + index,
                minutes * 60
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let feed = format!(
        "INSERT INTO seeded_posts (user_id, template, series_id, episode, spoiler, seconds_ago) \
         SELECT f.followee_id, t.template, picks.series_id, picks.episode, t.spoiler, t.seconds_ago \
         FROM (VALUES {feed}) AS t(n, template, pick, spoiler, seconds_ago) \
         JOIN (SELECT followee_id, row_number() OVER (ORDER BY followee_id) AS n \
               FROM follows WHERE follower_id = 1) AS f ON f.n = t.n \
         CROSS JOIN LATERAL ( \
             SELECT w.series_id, CASE t.pick WHEN 'seen' THEN w.progress \
                                             WHEN 'next' THEN w.progress + 1 END AS episode \
             FROM watchlist_entries w JOIN series s ON s.id = w.series_id \
             LEFT JOIN episodes next ON next.series_id = w.series_id AND next.number = w.progress + 1 \
             WHERE w.user_id = 1 AND CASE t.pick \
                 WHEN 'seen' THEN w.status IN ('watching', 'paused') AND w.progress > 0 AND s.episodes_count > 1 \
                 WHEN 'next' THEN w.status IN ('watching', 'paused', 'planned') AND next.id IS NOT NULL \
                                  AND (next.aired_at IS NULL OR next.aired_at <= now()) \
                 ELSE w.status = 'dropped' END \
             ORDER BY next.aired_at DESC NULLS LAST, w.series_id \
             LIMIT 1) AS picks"
    );

    for statement in [
        demo.as_str(),
        feed.as_str(),
        // Oldest first, so ids rise with time the way they do when people really post.
        "INSERT INTO posts (user_id, body, series_id, episode_number, spoiler, created_at, updated_at) \
         SELECT p.user_id, replace(replace(t.body, '{title}', coalesce(s.title, '')), '{ep}', coalesce(p.episode::text, '')), \
                p.series_id, p.episode, p.spoiler, \
                now() - make_interval(secs => p.seconds_ago), now() - make_interval(secs => p.seconds_ago) \
         FROM seeded_posts p \
         JOIN users u ON u.id = p.user_id \
         JOIN seeded_templates t ON t.id = p.template \
         LEFT JOIN series s ON s.id = p.series_id \
         WHERE p.episode IS NULL OR EXISTS ( \
             SELECT 1 FROM episodes e WHERE e.series_id = p.series_id AND e.number = p.episode) \
         ORDER BY p.seconds_ago DESC, p.user_id",
        "DROP TABLE seeded_posts",
        "DROP TABLE seeded_templates",
    ] {
        db::sqlx::query(db::sqlx::AssertSqlSafe(statement))
            .execute(&mut *native)
            .await?;
    }
    drop(native);

    // Removed posts for the Desk to show, never the staff's own.
    let moderator = STAFF
        .iter()
        .find(|(_, role)| *role == "moderator")
        .map_or(3, |(id, _)| *id) as i64;
    let staff = STAFF.len() as i64;
    // Each reason fits what it removes: an open post about an episode was a spoiler someone
    // didn't mark, a post about nothing was noise, and a post about a series linked a bootleg.
    let [spoiler, piracy, spam] = REMOVAL_REASONS;
    let removed = db::query!(
        "UPDATE posts SET removed_at = created_at + interval '2 hours', removed_by = {moderator}, \
         removal_reason = CASE WHEN episode_number IS NOT NULL AND NOT spoiler THEN {spoiler} \
                               WHEN series_id IS NULL THEN {spam} ELSE {piracy} END \
         WHERE id % 197 = 0 AND user_id > {staff}"
    )
    .update()
    .await?;

    #[derive(db::FromRow)]
    struct Counts {
        posts: i64,
        spoilers: i64,
    }
    let counts = db::query!("SELECT count(*) AS posts, count(*) FILTER (WHERE spoiler) AS spoilers FROM posts")
        .select_one_as::<Counts>()
        .await?;

    Ok(Report {
        posts: counts.as_ref().map_or(0, |counts| counts.posts as u64),
        spoilers: counts.as_ref().map_or(0, |counts| counts.spoilers as u64),
        removed,
    })
}

pub(super) fn unit(rng: &mut Rng) -> f64 {
    (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64
}

/// A number from 1 to `count`, low numbers far likelier.
fn skewed(rng: &mut Rng, count: u64, power: f64) -> u64 {
    ((count as f64 * unit(rng).powf(power)) as u64).min(count - 1) + 1
}
