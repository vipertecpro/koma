//! Track C's seed data: friendships, clubs, pages, events and market listings. Everything is
//! derived from the seed and the rows already there (fans, follows, the catalogue), so the same
//! seed always gives the same community.

use laravel::db::{self, sqlx::Postgres};

#[derive(Debug, Default)]
pub struct Report {
    pub friendships: u64,
    pub clubs: Clubs,
}

#[derive(Debug, Default)]
pub struct Clubs {
    pub clubs: u64,
    pub private: u64,
    pub members: u64,
    pub requests: u64,
    pub posts: u64,
}

/// Seeds every part of the community for fans 1 to `users`.
pub async fn seed(users: u64, seed: u64) -> laravel::Result<Report> {
    Ok(Report {
        friendships: friendships().await?,
        clubs: clubs(users, seed).await?,
    })
}

/// Seeded follows are random, so hardly anyone follows back. Real networks are full of mutual
/// follows, so about three follows in ten get a follow back a few hours later, chosen from the
/// pair itself so the same rows always come out. The demo fan's first eight follows all follow
/// back, so their friends list is never empty.
async fn friendships() -> laravel::Result<u64> {
    let connection = db::default_connection_for::<Postgres>()?;
    connection
        .query(
            "INSERT INTO follows (follower_id, followee_id, created_at) \
             SELECT followee_id, follower_id, created_at + interval '3 hours' FROM follows \
             WHERE (follower_id * 31 + followee_id * 17) % 100 < 30 \
                OR (follower_id = 1 AND followee_id IN ( \
                    SELECT followee_id FROM follows WHERE follower_id = 1 ORDER BY followee_id LIMIT 8)) \
             ON CONFLICT DO NOTHING",
        )
        .statement()
        .await?;
    connection
        .query(
            "UPDATE users SET followers_count = coalesce(fans.n, 0), following_count = coalesce(follows.n, 0) \
             FROM (SELECT followee_id AS id, count(*) AS n FROM follows GROUP BY followee_id) AS fans \
             FULL JOIN (SELECT follower_id AS id, count(*) AS n FROM follows GROUP BY follower_id) AS follows \
             ON follows.id = fans.id \
             WHERE users.id = coalesce(fans.id, follows.id) \
               AND (users.followers_count, users.following_count) IS DISTINCT FROM (coalesce(fans.n, 0), coalesce(follows.n, 0))",
        )
        .statement()
        .await?;

    Ok(db::query!(
        "SELECT count(*) FROM follows f JOIN follows b ON b.follower_id = f.followee_id AND b.followee_id = f.follower_id \
         WHERE f.follower_id < f.followee_id"
    )
    .scalar::<i64>()
    .await?
    .unwrap_or(0) as u64)
}

/// Clubs that aren't about one series, so browsing shows more than series fan clubs. The demo fan
/// owns the watch party and belongs to the retro night, which is private.
const THEMED_CLUBS: [(&str, &str, &str, &str); 8] = [
    (
        "weekly-watch-party",
        "Weekly watch party",
        "We pick one episode a week and watch it together on Saturday at 21:00 Japan time.",
        "public",
    ),
    (
        "sakuga-appreciation",
        "Sakuga appreciation",
        "Frame-by-frame love for great animation. Post the cut, the episode and the animator.",
        "public",
    ),
    (
        "cosplay-workshop",
        "Cosplay workshop",
        "Patterns, wigs, armour and last-minute help before a convention.",
        "public",
    ),
    (
        "manga-readers",
        "Manga readers",
        "For readers who are ahead of the anime. Tag your spoilers.",
        "public",
    ),
    (
        "retro-anime-night",
        "Retro anime night",
        "Anything older than you are. Members only, so we can share our worn-out tapes.",
        "private",
    ),
    (
        "mecha-hangar",
        "Mecha hangar",
        "Giant robots, model kits and arguments about real robots.",
        "public",
    ),
    (
        "seiyuu-corner",
        "Seiyuu corner",
        "The voices behind the characters, and where else you've heard them.",
        "public",
    ),
    (
        "first-anime-club",
        "My first anime",
        "New to anime? Ask anything. Nobody here will laugh at your first pick.",
        "public",
    ),
];

/// Clubs about the most-watched series and a handful of themed ones, with an owner, two
/// moderators and members, join requests for the private ones, notices and posts. One club in
/// four is private and one is suspended, so the Desk has something to show. Every choice comes
/// from the club's rank and the seed, so the same seed gives the same clubs.
async fn clubs(users: u64, seed: u64) -> laravel::Result<Clubs> {
    let users = users.max(1) as i64;
    let offset = (seed % 9973) as i64;
    let series_clubs = (users / 250).clamp(12, 2000);
    let moderator = super::fans::STAFF
        .iter()
        .find(|(_, role)| *role == "moderator")
        .map_or(3, |(id, _)| *id) as i64;

    // Seeding the people empties the clubs through their foreign keys; this covers a re-run.
    db::query!("DELETE FROM clubs").statement().await?;

    for (slug, name, description, visibility) in THEMED_CLUBS {
        db::query!(
            "INSERT INTO clubs (slug, name, description, visibility, created_at, updated_at) \
             VALUES ({slug}, {name}, {description}, {visibility}, now() - interval '400 days', now() - interval '400 days')"
        )
        .statement()
        .await?;
    }
    db::query!(
        "INSERT INTO clubs (slug, name, description, visibility, series_id, created_at, updated_at) \
         SELECT p.slug || '-club', left(p.title, 55) || ' club', \
                left('Fans of ' || p.title || ' talking episodes, theories and favourite scenes.', 500), \
                CASE WHEN p.rank % 4 = 0 THEN 'private' ELSE 'public' END, p.id, \
                now() - make_interval(days => (p.rank * 7 % 380)::int), now() - make_interval(days => (p.rank * 7 % 380)::int) \
         FROM ( \
             SELECT s.id, s.title, regexp_replace(left(s.slug, 50), '-+$', '') AS slug, \
                    row_number() OVER (ORDER BY s.watchers_count DESC, s.id) AS rank \
             FROM series s WHERE s.slug ~ '^[a-z0-9]+(-[a-z0-9]+)*$' \
             ORDER BY s.watchers_count DESC, s.id LIMIT {series_clubs}) AS p \
         ORDER BY p.rank \
         ON CONFLICT (slug) DO NOTHING"
    )
    .statement()
    .await?;

    // The owner, two moderators and a crowd that shrinks with the club's rank. The demo fan
    // (row 1) owns the watch party.
    db::query!(
        "INSERT INTO club_members (club_id, user_id, role, created_at) \
         SELECT c.id, CASE WHEN c.slug = 'weekly-watch-party' THEN 1 \
                           ELSE 1 + ((c.rank * 7919 + {offset}) % {users}) END, 'owner', c.created_at \
         FROM (SELECT id, slug, created_at, row_number() OVER (ORDER BY id) AS rank FROM clubs) AS c"
    )
    .statement()
    .await?;
    db::query!(
        "INSERT INTO club_members (club_id, user_id, role, created_at) \
         SELECT c.id, 1 + ((c.rank * 104729 + k * 7919 + {offset}) % {users}), \
                CASE WHEN k <= 2 THEN 'moderator' ELSE 'member' END, \
                c.created_at + make_interval(hours => k::int) \
         FROM (SELECT id, created_at, row_number() OVER (ORDER BY id) AS rank, \
                      least(400, greatest(6, {users} / (row_number() OVER (ORDER BY id) + 3))) AS size \
               FROM clubs) AS c \
         CROSS JOIN LATERAL generate_series(1, c.size) AS k \
         ON CONFLICT DO NOTHING"
    )
    .statement()
    .await?;
    db::query!(
        "INSERT INTO club_members (club_id, user_id, role, created_at) \
         SELECT id, 1, 'member', created_at + interval '1 day' FROM clubs WHERE slug = 'retro-anime-night' \
         ON CONFLICT DO NOTHING"
    )
    .statement()
    .await?;

    // People waiting at each private club's door, and the demo fan at the first one's.
    db::query!(
        "INSERT INTO club_requests (club_id, user_id, message, created_at) \
         SELECT c.id, 1 + ((c.rank * 31 + k * 977 + {offset}) % {users}), \
                CASE WHEN k = 1 THEN 'I''ve been watching since the first season. Can I join?' ELSE '' END, \
                now() - make_interval(hours => k * 5) \
         FROM (SELECT id, row_number() OVER (ORDER BY id) AS rank FROM clubs WHERE visibility = 'private') AS c \
         CROSS JOIN generate_series(1, 3) AS k \
         WHERE NOT EXISTS (SELECT 1 FROM club_members m WHERE m.club_id = c.id \
                           AND m.user_id = 1 + ((c.rank * 31 + k * 977 + {offset}) % {users})) \
         ON CONFLICT DO NOTHING"
    )
    .statement()
    .await?;
    db::query!(
        "INSERT INTO club_requests (club_id, user_id, message, created_at) \
         SELECT c.id, 1, 'Long-time fan, would love to join the discussion.', now() - interval '2 hours' \
         FROM clubs c WHERE c.visibility = 'private' AND c.series_id IS NOT NULL \
           AND NOT EXISTS (SELECT 1 FROM club_members m WHERE m.club_id = c.id AND m.user_id = 1) \
         ORDER BY c.id LIMIT 1 \
         ON CONFLICT DO NOTHING"
    )
    .statement()
    .await?;

    db::query!(
        "INSERT INTO club_notices (club_id, user_id, title, body, pinned, created_at) \
         SELECT c.id, m.user_id, n.title, n.body, n.pinned, c.created_at + make_interval(days => n.day) \
         FROM clubs c \
         JOIN club_members m ON m.club_id = c.id AND m.role = 'owner' \
         CROSS JOIN (VALUES \
             ('Welcome!', 'Say hello in the posts and tell us your favourite episode. Be kind, and tag spoilers.', true, 1), \
             ('Saturday watch party', 'We watch together on Saturdays at 21:00 Japan time. Bring snacks and theories.', false, 3) \
         ) AS n(title, body, pinned, day)"
    )
    .statement()
    .await?;

    // A few posts in every club from its first members, one of them a spoiler.
    db::query!(
        "INSERT INTO posts (user_id, body, series_id, spoiler, club_id, created_at, updated_at) \
         SELECT m.user_id, t.body, c.series_id, t.spoiler, c.id, \
                c.created_at + make_interval(days => 2 + t.n), c.created_at + make_interval(days => 2 + t.n) \
         FROM clubs c \
         JOIN (SELECT club_id, user_id, row_number() OVER (PARTITION BY club_id ORDER BY created_at, user_id) AS n \
               FROM club_members) AS m ON m.club_id = c.id \
         JOIN (VALUES \
             (1, 'Hi everyone! Glad this club exists. What got you into it?', false), \
             (2, 'Rewatched my favourite episode last night and it still holds up.', false), \
             (3, 'That reveal at the end changes how I read every scene before it.', true), \
             (4, 'Anyone up for the watch party this weekend? I''ll bring the theories.', false), \
             (5, 'The soundtrack has been on repeat all week. Which track is yours?', false) \
         ) AS t(n, body, spoiler) ON t.n = m.n"
    )
    .statement()
    .await?;

    db::query!(
        "UPDATE clubs c SET members_count = m.n \
         FROM (SELECT club_id, count(*) AS n FROM club_members GROUP BY club_id) AS m WHERE m.club_id = c.id"
    )
    .statement()
    .await?;
    // One club broke the rules, so the Desk's suspended tab isn't empty.
    db::query!(
        "UPDATE clubs SET suspended_at = now() - interval '1 day', suspended_by = {moderator}, \
         suspension_reason = 'Sharing links to pirated episodes.' \
         WHERE id = (SELECT id FROM clubs WHERE series_id IS NOT NULL AND visibility = 'public' ORDER BY id DESC LIMIT 1)"
    )
    .statement()
    .await?;

    let counts = db::query!(
        "SELECT (SELECT count(*) FROM clubs), (SELECT count(*) FROM clubs WHERE visibility = 'private'), \
                (SELECT count(*) FROM club_members), (SELECT count(*) FROM club_requests), \
                (SELECT count(*) FROM posts WHERE club_id IS NOT NULL)"
    )
    .select_one_as::<(i64, i64, i64, i64, i64)>()
    .await?
    .unwrap_or_default();

    Ok(Clubs {
        clubs: counts.0 as u64,
        private: counts.1 as u64,
        members: counts.2 as u64,
        requests: counts.3 as u64,
        posts: counts.4 as u64,
    })
}
