//! Track C's seed data: friendships, clubs, pages, events and market listings. Everything is
//! derived from the seed and the rows already there (fans, follows, the catalogue), so the same
//! seed always gives the same community.

use laravel::db::{self, sqlx::Postgres};

#[derive(Debug, Default)]
pub struct Report {
    pub friendships: u64,
    pub clubs: Clubs,
    pub pages: Pages,
    pub events: Events,
}

#[derive(Debug, Default)]
pub struct Clubs {
    pub clubs: u64,
    pub private: u64,
    pub members: u64,
    pub requests: u64,
    pub posts: u64,
}

#[derive(Debug, Default)]
pub struct Pages {
    pub pages: u64,
    pub verified: u64,
    pub waiting: u64,
    pub follows: u64,
    pub posts: u64,
}

#[derive(Debug, Default)]
pub struct Events {
    pub events: u64,
    pub going: u64,
    pub interested: u64,
    pub full: u64,
}

/// Seeds every part of the community for fans 1 to `users`.
pub async fn seed(users: u64, seed: u64) -> laravel::Result<Report> {
    Ok(Report {
        friendships: friendships().await?,
        clubs: clubs(users, seed).await?,
        pages: pages(users, seed).await?,
        events: events(users, seed).await?,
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

/// Hand-written pages, so the list opens on something that reads well. Every name is invented:
/// no real studio, creator or group. `(slug, name, kind, about, website, state)`, where the state
/// is how the badge or the Desk sees it.
const THEMED_PAGES: [(&str, &str, &str, &str, &str, &str); 13] = [
    (
        "paper-crane-animation",
        "Paper Crane Animation",
        "studio",
        "A small studio making hand-drawn shorts and opening sequences. Production notes and key frames from our desks.",
        "https://paper-crane.example",
        "verified",
    ),
    (
        "lantern-fox-pictures",
        "Lantern Fox Pictures",
        "studio",
        "Feature films about folklore and the sea. Trailers, staff interviews and screening dates.",
        "https://lantern-fox.example",
        "verified",
    ),
    (
        "tidewater-motion-works",
        "Tidewater Motion Works",
        "studio",
        "Mecha, science fiction and a lot of cel-shaded 3D. Behind the scenes every Friday.",
        "",
        "verified",
    ),
    (
        "moonbeam-frame-studio",
        "Moonbeam Frame Studio",
        "studio",
        "Slice-of-life series and music videos, drawn in Osaka.",
        "https://moonbeam-frame.example",
        "waiting",
    ),
    (
        "aki-sketches-mecha",
        "Aki Sketches Mecha",
        "creator",
        "Mecha fan art, line-art timelapses and the odd tutorial.",
        "",
        "verified",
    ),
    (
        "rens-cosplay-forge",
        "Ren's Cosplay Forge",
        "creator",
        "Armour builds, foam smithing and convention photos.",
        "",
        "",
    ),
    (
        "lofi-openings-by-sora",
        "Lofi Openings by Sora",
        "creator",
        "Anime openings rearranged for lofi piano. A new track every month.",
        "",
        "declined",
    ),
    (
        "subtitle-lanterns",
        "Subtitle Lanterns",
        "creator",
        "Hobby translators writing about the craft of subtitling: timing, honorifics and puns.",
        "",
        "",
    ),
    (
        "midnight-screening-crew",
        "Midnight Screening Crew",
        "fan_group",
        "Late-night anime screenings in small cinemas and online, with a quiz at the interval.",
        "",
        "waiting",
    ),
    (
        "riverside-anime-society",
        "Riverside Anime Society",
        "fan_group",
        "A student society: weekly showings, a summer trip and a lot of tea.",
        "",
        "",
    ),
    (
        "lotus-lane-anime-circle",
        "Lotus Lane Anime Circle",
        "fan_group",
        "Meetups, cosplay picnics and watch parties, in Hindi and English.",
        "",
        "",
    ),
    (
        "harbour-con-crew",
        "Harbour Con Crew",
        "fan_group",
        "The volunteers behind a small seaside convention. Dates, guests and how to help.",
        "",
        "waiting",
    ),
    (
        "free-episodes-daily",
        "Free Episodes Daily",
        "fan_group",
        "Every new episode, free, every day.",
        "",
        "suspended",
    ),
];

/// How many hand-written pages there are, for the queries that treat them apart.
const THEMED: i64 = THEMED_PAGES.len() as i64;

/// Pages: the hand-written ones above, then a creator page or fan circle for some fans, with
/// managers, followers, posts and the badge requests staff work through. The demo fan owns the
/// screening crew (waiting for its badge) and helps run Paper Crane Animation.
async fn pages(users: u64, seed: u64) -> laravel::Result<Pages> {
    let users = users.max(1) as i64;
    let offset = (seed % 9973) as i64;
    let generated = (users / 400).clamp(20, 1500);
    let staff = |wanted: &str| {
        super::fans::STAFF
            .iter()
            .find(|(_, role)| *role == wanted)
            .map_or(1, |(id, _)| *id) as i64
    };
    let (admin, moderator) = (staff("admin"), staff("moderator"));

    // Page posts go with their pages.
    db::query!("DELETE FROM pages").statement().await?;

    for (rank, (slug, name, kind, about, website, _)) in THEMED_PAGES.into_iter().enumerate() {
        let website = Some(website).filter(|website| !website.is_empty());
        let days = 500 - rank as i32 * 20;
        db::query!(
            "INSERT INTO pages (slug, name, kind, about, website, created_at, updated_at) \
             VALUES ({slug}, {name}, {kind}, {about}, {website}, \
                     now() - make_interval(days => {days}), now() - make_interval(days => {days}))"
        )
        .statement()
        .await?;
    }
    // A fan's own page: named after them, at an address made from their handle.
    db::query!(
        "INSERT INTO pages (slug, name, kind, about, created_at, updated_at) \
         SELECT f.base || CASE WHEN f.circle THEN '-circle' ELSE '-creates' END, \
                CASE WHEN f.circle THEN split_part(f.name, ' ', 1) || '''s Anime Circle' ELSE left(f.name, 50) || ' Creates' END, \
                CASE WHEN f.circle THEN 'fan_group' ELSE 'creator' END, \
                CASE f.id % 4 \
                    WHEN 0 THEN 'Fan art, mostly of the shows airing this season.' \
                    WHEN 1 THEN 'Cosplay builds and photos from conventions.' \
                    WHEN 2 THEN 'Watch parties and long chats about endings.' \
                    ELSE 'AMVs, edits and the occasional cover song.' END, \
                now() - make_interval(days => (f.k % 300)::int), now() - make_interval(days => (f.k % 300)::int) \
         FROM ( \
             SELECT k, u.id, u.name, u.id % 3 = 0 AS circle, \
                    left(trim(both '-' from regexp_replace(lower(u.handle), '[^a-z0-9]+', '-', 'g')), 48) AS base \
             FROM generate_series(1, {generated}) AS k \
             JOIN users u ON u.id = 7 + ((k * 7919 + {offset}) % greatest({users} - 6, 1)) \
             WHERE u.banned_at IS NULL) AS f \
         WHERE f.base ~ '^[a-z0-9]+(-[a-z0-9]+)*$' \
         ON CONFLICT (slug) DO NOTHING"
    )
    .statement()
    .await?;

    // Owners: the demo fan for the screening crew, the fan a generated page is named after, and a
    // fan picked from the rank for the rest. Then up to two managers each.
    db::query!(
        "INSERT INTO page_managers (page_id, user_id, role, created_at) \
         SELECT p.id, CASE WHEN p.slug = 'midnight-screening-crew' THEN 1 \
                           WHEN p.rank > {THEMED} THEN coalesce( \
                               (SELECT u.id FROM users u \
                                WHERE left(trim(both '-' from regexp_replace(lower(u.handle), '[^a-z0-9]+', '-', 'g')), 48) \
                                    = regexp_replace(p.slug, '-(creates|circle)$', '') ORDER BY u.id LIMIT 1), 1) \
                           ELSE 7 + ((p.rank * 7919 + {offset}) % greatest({users} - 6, 1)) END, \
                'owner', p.created_at \
         FROM (SELECT id, slug, created_at, row_number() OVER (ORDER BY id) AS rank FROM pages) AS p"
    )
    .statement()
    .await?;
    db::query!(
        "INSERT INTO page_managers (page_id, user_id, role, created_at) \
         SELECT p.id, 7 + ((p.rank * 104729 + k * 7919 + {offset}) % greatest({users} - 6, 1)), 'manager', \
                p.created_at + make_interval(days => k::int) \
         FROM (SELECT id, created_at, row_number() OVER (ORDER BY id) AS rank FROM pages) AS p \
         CROSS JOIN generate_series(1, 2) AS k \
         WHERE p.rank <= {THEMED} OR (p.rank + k) % 3 = 0 \
         ON CONFLICT DO NOTHING"
    )
    .statement()
    .await?;
    db::query!(
        "INSERT INTO page_managers (page_id, user_id, role) \
         SELECT id, 1, 'manager' FROM pages WHERE slug = 'paper-crane-animation' ON CONFLICT DO NOTHING"
    )
    .statement()
    .await?;

    // Followers, fewer the further down the list; the demo fan follows the first five.
    db::query!(
        "INSERT INTO page_follows (page_id, user_id, created_at) \
         SELECT p.id, 1 + ((p.rank * 7907 + k * 104723 + {offset}) % {users}), p.created_at + make_interval(hours => k::int) \
         FROM (SELECT id, created_at, row_number() OVER (ORDER BY id) AS rank FROM pages) AS p \
         CROSS JOIN LATERAL generate_series(1, greatest(2, least(1000, {users} / (p.rank * 4 + 4)))) AS k \
         ON CONFLICT DO NOTHING"
    )
    .statement()
    .await?;
    db::query!(
        "INSERT INTO page_follows (page_id, user_id) \
         SELECT id, 1 FROM pages ORDER BY id LIMIT 5 ON CONFLICT DO NOTHING"
    )
    .statement()
    .await?;
    db::query!(
        "UPDATE pages p SET followers_count = f.n \
         FROM (SELECT page_id, count(*) AS n FROM page_follows GROUP BY page_id) AS f WHERE f.page_id = p.id"
    )
    .statement()
    .await?;

    // Posts as the page, written by its owner: three for the hand-written pages, one for the rest.
    db::query!(
        "INSERT INTO posts (user_id, body, page_id, created_at, updated_at) \
         SELECT m.user_id, t.body, p.id, \
                now() - make_interval(days => (p.rank % 20)::int + t.n * 3), \
                now() - make_interval(days => (p.rank % 20)::int + t.n * 3) \
         FROM (SELECT id, kind, row_number() OVER (ORDER BY id) AS rank FROM pages) AS p \
         JOIN page_managers m ON m.page_id = p.id AND m.role = 'owner' \
         JOIN (VALUES \
             (1, 'studio', 'New key visual for our next short. The background team outdid themselves.'), \
             (2, 'studio', 'We''re hiring in-betweeners for the spring production. Portfolios welcome.'), \
             (3, 'studio', 'Thank you for 100 days of watching! A staff Q&A goes up next week.'), \
             (1, 'creator', 'Finished piece: three weeks of evenings. Timelapse in the comments.'), \
             (2, 'creator', 'Taking requests for next month. Tell me which character to try.'), \
             (3, 'creator', 'Work-in-progress shot. Still fighting the hands.'), \
             (1, 'fan_group', 'Next meetup is on Saturday. Bring a friend and your favourite opening.'), \
             (2, 'fan_group', 'Thanks to everyone who came last time. Photos are up!'), \
             (3, 'fan_group', 'Vote for the next screening in the comments.') \
         ) AS t(n, kind, body) ON t.kind = p.kind \
         WHERE t.n = 1 OR p.rank <= {THEMED}"
    )
    .statement()
    .await?;

    // The badge: approved, waiting and declined requests as the state column says, and one page
    // staff suspended.
    for (slug, _, _, _, _, state) in THEMED_PAGES {
        match state {
            "verified" => {
                db::query!(
                    "WITH page AS ( \
                         UPDATE pages SET verified_at = created_at + interval '20 days', verified_by = {admin} \
                         WHERE slug = {slug} RETURNING id, created_at) \
                     INSERT INTO page_verifications \
                         (page_id, requested_by, evidence, status, reviewed_by, reviewed_at, note, created_at) \
                     SELECT page.id, m.user_id, 'Our official site links to this page from its contact section.', \
                            'approved', {admin}, page.created_at + interval '20 days', 'Checked the link on the site.', \
                            page.created_at + interval '18 days' \
                     FROM page JOIN page_managers m ON m.page_id = page.id AND m.role = 'owner'"
                )
                .statement()
                .await?;
            }
            "waiting" | "declined" => {
                let declined = state == "declined";
                let status = if declined { "declined" } else { "pending" };
                let reviewer = declined.then_some(admin);
                let note = declined.then_some("We couldn't match this page to the account you linked.");
                db::query!(
                    "INSERT INTO page_verifications \
                         (page_id, requested_by, evidence, status, reviewed_by, reviewed_at, note, created_at) \
                     SELECT p.id, m.user_id, \
                            'Our announcement post names this page: see the pinned post on our other accounts.', \
                            {status}, {reviewer}, CASE WHEN {declined} THEN now() - interval '2 days' END, \
                            {note}, now() - interval '3 days' \
                     FROM pages p JOIN page_managers m ON m.page_id = p.id AND m.role = 'owner' WHERE p.slug = {slug}"
                )
                .statement()
                .await?;
            }
            "suspended" => {
                db::query!(
                    "UPDATE pages SET suspended_at = now() - interval '1 day', suspended_by = {moderator}, \
                     suspension_reason = 'Links to pirated streams in every post.' WHERE slug = {slug}"
                )
                .statement()
                .await?;
            }
            _ => {}
        }
    }

    let counts = db::query!(
        "SELECT (SELECT count(*) FROM pages), (SELECT count(*) FROM pages WHERE verified_at IS NOT NULL), \
                (SELECT count(*) FROM page_verifications WHERE status = 'pending'), \
                (SELECT count(*) FROM page_follows), (SELECT count(*) FROM posts WHERE page_id IS NOT NULL)"
    )
    .select_one_as::<(i64, i64, i64, i64, i64)>()
    .await?
    .unwrap_or_default();

    Ok(Pages {
        pages: counts.0 as u64,
        verified: counts.1 as u64,
        waiting: counts.2 as u64,
        follows: counts.3 as u64,
        posts: counts.4 as u64,
    })
}

/// A hand-written event. `host` is `club:{slug}`, `page:{slug}` or `fan`; `days` and `hour` are
/// counted from today on the host's own clock.
struct Themed {
    title: &'static str,
    kind: &'static str,
    host: &'static str,
    zone: &'static str,
    days: i32,
    hour: i32,
    hours: i32,
    city: Option<&'static str>,
    venue: Option<&'static str>,
    address: Option<&'static str>,
    link: Option<&'static str>,
    for_going: bool,
    capacity: Option<i32>,
    /// `upcoming`, `full`, `cancelled`, `suspended` or `past`.
    state: &'static str,
    about: &'static str,
}

const THEMED_EVENTS: [Themed; 14] = [
    Themed {
        title: "Season finale watch party",
        kind: "screening",
        host: "club:weekly-watch-party",
        zone: "Asia/Tokyo",
        days: 3,
        hour: 21,
        hours: 2,
        city: None,
        venue: None,
        address: None,
        link: Some("https://watch.koma.test/weekly"),
        for_going: false,
        capacity: None,
        state: "upcoming",
        about: "We press play together at nine. Chat stays spoiler-free until the credits roll.",
    },
    Themed {
        title: "First-timers' anime night",
        kind: "screening",
        host: "club:first-anime-club",
        zone: "America/Los_Angeles",
        days: 1,
        hour: 18,
        hours: 2,
        city: None,
        venue: None,
        address: None,
        link: Some("https://watch.koma.test/first-timers"),
        for_going: true,
        capacity: Some(80),
        state: "upcoming",
        about: "Never watched anime? Three first episodes, picked to be easy to love.",
    },
    Themed {
        title: "Anime society welcome meetup",
        kind: "meetup",
        host: "page:riverside-anime-society",
        zone: "Europe/London",
        days: 4,
        hour: 18,
        hours: 3,
        city: Some("Manchester"),
        venue: Some("The Lantern, back room"),
        address: Some("12 Canal Street"),
        link: None,
        for_going: false,
        capacity: Some(30),
        state: "full",
        about: "Meet the society, swap recommendations and sign up for the spring screenings.",
    },
    Themed {
        title: "Midnight screening: festival favourites",
        kind: "screening",
        host: "page:midnight-screening-crew",
        zone: "Asia/Kolkata",
        days: 5,
        hour: 23,
        hours: 3,
        city: Some("Bengaluru"),
        venue: Some("Lotus Lane cinema, hall 2"),
        address: Some("44 Lotus Lane, Indiranagar"),
        link: None,
        for_going: true,
        capacity: Some(120),
        state: "upcoming",
        about: "Two festival films back to back. Tea and samosas at the interval.",
    },
    Themed {
        title: "Sakuga breakdown: the rooftop chase",
        kind: "screening",
        host: "club:sakuga-appreciation",
        zone: "Europe/London",
        days: 6,
        hour: 19,
        hours: 2,
        city: None,
        venue: None,
        address: None,
        link: Some("https://watch.koma.test/sakuga"),
        for_going: false,
        capacity: None,
        state: "upcoming",
        about: "Frame by frame through one cut, with the key animator's layouts beside it.",
    },
    Themed {
        title: "Convention crew planning call",
        kind: "meetup",
        host: "page:harbour-con-crew",
        zone: "Australia/Sydney",
        days: 8,
        hour: 19,
        hours: 1,
        city: None,
        venue: None,
        address: None,
        link: Some("https://call.koma.test/harbour"),
        for_going: true,
        capacity: Some(40),
        state: "upcoming",
        about: "Volunteers welcome. We split up the panels, the queue and the cosplay stage.",
    },
    Themed {
        title: "Retro night: 80s OVA double bill",
        kind: "screening",
        host: "club:retro-anime-night",
        zone: "America/New_York",
        days: 9,
        hour: 20,
        hours: 4,
        city: Some("Brooklyn"),
        venue: Some("The members' loft"),
        address: Some("Third floor, 210 Bedford Avenue"),
        link: None,
        for_going: true,
        capacity: Some(25),
        state: "upcoming",
        about: "Two tapes, one projector, and the snacks of the era.",
    },
    Themed {
        title: "Cosplay day at the riverside park",
        kind: "cosplay",
        host: "club:cosplay-workshop",
        zone: "Asia/Kolkata",
        days: 12,
        hour: 10,
        hours: 7,
        city: Some("Pune"),
        venue: Some("Riverside park bandstand"),
        address: Some("North gate, Riverside Road"),
        link: None,
        for_going: true,
        capacity: Some(60),
        state: "upcoming",
        about: "Photo walks every hour, a repair table for emergencies and a group shot at four.",
    },
    Themed {
        title: "Opening songs karaoke night",
        kind: "meetup",
        host: "fan",
        zone: "Asia/Tokyo",
        days: 2,
        hour: 19,
        hours: 3,
        city: Some("Tokyo"),
        venue: Some("Karaoke box, room 7"),
        address: Some("Shibuya, two minutes from the station"),
        link: None,
        for_going: true,
        capacity: Some(12),
        state: "upcoming",
        about: "Openings only. Endings if we've run out of openings, which we won't.",
    },
    Themed {
        title: "Mecha model build-along",
        kind: "other",
        host: "club:mecha-hangar",
        zone: "Asia/Tokyo",
        days: 15,
        hour: 14,
        hours: 3,
        city: None,
        venue: None,
        address: None,
        link: Some("https://watch.koma.test/hangar"),
        for_going: false,
        capacity: None,
        state: "upcoming",
        about: "Bring a kit, any grade. Cameras on hands, not faces.",
    },
    Themed {
        title: "Short film premiere",
        kind: "screening",
        host: "page:paper-crane-animation",
        zone: "Asia/Tokyo",
        days: 25,
        hour: 19,
        hours: 2,
        city: None,
        venue: None,
        address: None,
        link: Some("https://watch.koma.test/paper-crane"),
        for_going: false,
        capacity: Some(500),
        state: "upcoming",
        about: "Our new short, then the director and the background team answer questions.",
    },
    Themed {
        title: "Voice actor Q&A listening session",
        kind: "other",
        host: "club:seiyuu-corner",
        zone: "Asia/Tokyo",
        days: 20,
        hour: 20,
        hours: 2,
        city: None,
        venue: None,
        address: None,
        link: None,
        for_going: false,
        capacity: None,
        state: "cancelled",
        about: "We'll listen to the radio Q&A together and translate as we go.",
    },
    Themed {
        title: "Free episodes marathon",
        kind: "screening",
        host: "fan",
        zone: "Europe/Berlin",
        days: 7,
        hour: 18,
        hours: 10,
        city: None,
        venue: None,
        address: None,
        link: Some("https://free-episodes.example/stream"),
        for_going: false,
        capacity: None,
        state: "suspended",
        about: "Every episode, free, no sign-up.",
    },
    Themed {
        title: "Summer cosplay picnic",
        kind: "cosplay",
        host: "club:cosplay-workshop",
        zone: "Asia/Kolkata",
        days: -20,
        hour: 11,
        hours: 5,
        city: Some("Pune"),
        venue: Some("Riverside park lawn"),
        address: None,
        link: None,
        for_going: false,
        capacity: None,
        state: "past",
        about: "Thanks to everyone who came. Photos are in the club.",
    },
];

/// Events: the hand-written ones above, then a few for every few hundred fans, spread over the
/// next half year across nine time zones. Answers follow, never more going than the capacity.
/// The demo fan hosts the watch party (its club) and the midnight screening (its page), is going
/// to two events and interested in a third.
async fn events(users: u64, seed: u64) -> laravel::Result<Events> {
    let users = users.max(1) as i64;
    let offset = (seed % 9973) as i64;
    let generated = (users / 250).clamp(40, 4000);
    let moderator = super::fans::STAFF
        .iter()
        .find(|(_, role)| *role == "moderator")
        .map_or(1, |(id, _)| *id) as i64;

    db::query!("DELETE FROM events").statement().await?;
    let full = THEMED_EVENTS
        .iter()
        .find(|event| event.state == "full")
        .map_or("", |event| event.title);

    for (rank, event) in THEMED_EVENTS.iter().enumerate() {
        let rank = rank as i64 + 1;
        let (club, page) = match event.host.split_once(':') {
            Some(("club", slug)) => (Some(slug), None),
            Some(("page", slug)) => (None, Some(slug)),
            _ => (None, None),
        };
        let Themed {
            title,
            kind,
            zone,
            days,
            hour,
            hours,
            city,
            venue,
            address,
            link,
            for_going,
            capacity,
            about,
            ..
        } = *event;
        let online = city.is_none();
        // The maker: a moderator of the club, a manager of the page, or a fan picked by rank. The
        // start is the host's wall clock turned into UTC by Postgres, so a date across a
        // daylight-saving change still lands on the hour.
        db::query!(
            "INSERT INTO events (user_id, club_id, page_id, title, description, kind, online, starts_at, ends_at, \
                                 time_zone, city, venue, address, link, where_for_going, capacity, created_at, updated_at) \
             SELECT coalesce( \
                        (SELECT m.user_id FROM club_members m WHERE m.club_id = c.id AND m.role IN ('owner', 'moderator') \
                         ORDER BY m.user_id = 1 DESC, m.role = 'owner' DESC, m.user_id LIMIT 1), \
                        (SELECT m.user_id FROM page_managers m WHERE m.page_id = p.id \
                         ORDER BY m.user_id = 1 DESC, m.role = 'owner' DESC, m.user_id LIMIT 1), \
                        7 + (({rank} * 7919 + {offset}) % greatest({users} - 6, 1))), \
                    c.id, p.id, {title}, {about}, {kind}, {online}, s.at, s.at + make_interval(hours => {hours}), \
                    {zone}, {city}, {venue}, {address}, {link}, {for_going}, {capacity}, \
                    least(s.at, now() AT TIME ZONE 'UTC') - interval '9 days', least(s.at, now() AT TIME ZONE 'UTC') - interval '9 days' \
             FROM (SELECT {zone}::text AS zone, {days}::int AS days, {hour}::int AS hour) AS z \
             CROSS JOIN LATERAL (SELECT ((date_trunc('day', now() AT TIME ZONE z.zone) \
                                          + make_interval(days => z.days, hours => z.hour)) \
                                         AT TIME ZONE z.zone) AT TIME ZONE 'UTC' AS at) AS s \
             LEFT JOIN clubs c ON c.slug = {club} \
             LEFT JOIN pages p ON p.slug = {page} \
             WHERE ({club}::text IS NULL OR c.id IS NOT NULL) AND ({page}::text IS NULL OR p.id IS NOT NULL)"
        )
        .statement()
        .await?;
    }

    // Fans' own events: a watch party, meetup or cosplay day each, named after a show in the
    // catalogue, a third of them in person in a city in the host's zone.
    db::query!(
        "INSERT INTO events (user_id, title, description, kind, online, starts_at, ends_at, time_zone, city, \
                             venue, link, capacity, created_at, updated_at) \
         SELECT f.user_id, \
                left(CASE f.kind WHEN 'screening' THEN 'Watch party: ' WHEN 'meetup' THEN 'Fan meetup: ' \
                                 WHEN 'cosplay' THEN 'Cosplay day: ' ELSE 'Fan night: ' END \
                     || coalesce(s.title, 'this season''s favourites'), 100), \
                CASE f.k % 3 WHEN 0 THEN 'Come as you are. Spoilers only after the credits.' \
                             WHEN 1 THEN 'Small group, friendly chat, bring snacks.' \
                             ELSE '' END, \
                f.kind, f.online, f.at, f.at + make_interval(hours => 2 + (f.k % 4)::int), f.zone, \
                CASE WHEN f.online THEN NULL ELSE f.city END, \
                CASE WHEN f.online OR f.k % 2 = 0 THEN NULL ELSE 'Community hall, room ' || (1 + f.k % 9) END, \
                CASE WHEN f.online AND f.k % 2 = 0 THEN 'https://watch.koma.test/fans/' || f.k END, \
                CASE WHEN f.k % 4 = 0 THEN (10 + f.k % 5 * 10)::int END, \
                least(f.at, now() AT TIME ZONE 'UTC') - make_interval(days => (1 + f.k % 20)::int), \
                least(f.at, now() AT TIME ZONE 'UTC') - make_interval(days => (1 + f.k % 20)::int) \
         FROM ( \
             SELECT k, 7 + ((k * 104729 + {offset}) % greatest({users} - 6, 1)) AS user_id, \
                    (ARRAY['screening', 'meetup', 'cosplay', 'screening', 'other'])[1 + k % 5] AS kind, \
                    k % 3 <> 0 AS online, z.zone, z.city, \
                    ((date_trunc('day', now() AT TIME ZONE z.zone) \
                      + make_interval(days => (1 + (k * 37) % 180)::int, hours => (10 + k % 13)::int)) \
                     AT TIME ZONE z.zone) AT TIME ZONE 'UTC' AS at \
             FROM generate_series(1, {generated}) AS k \
             JOIN (VALUES (0, 'Asia/Tokyo', 'Osaka'), (1, 'Asia/Kolkata', 'Mumbai'), (2, 'Europe/London', 'London'), \
                          (3, 'America/New_York', 'Toronto'), (4, 'America/Los_Angeles', 'Seattle'), \
                          (5, 'Asia/Manila', 'Manila'), (6, 'Europe/Berlin', 'Berlin'), \
                          (7, 'America/Sao_Paulo', 'São Paulo'), (8, 'Australia/Sydney', 'Melbourne')) \
                  AS z(n, zone, city) ON z.n = k % 9) AS f \
         JOIN users u ON u.id = f.user_id AND u.banned_at IS NULL \
         LEFT JOIN (SELECT title, row_number() OVER (ORDER BY id) AS rn, count(*) OVER () AS total FROM series) AS s \
             ON s.rn = 1 + (f.k * 7) % s.total"
    )
    .statement()
    .await?;

    // Answers: going (never past the capacity, and exactly up to it for the full one) and
    // interested, fewer for later events. Duplicates fall away; the counts come from the rows.
    db::query!(
        "INSERT INTO event_rsvps (event_id, user_id, status, remind, created_at, updated_at) \
         SELECT e.id, 1 + ((e.id * 7907 + k * 104723 + {offset}) % {users}), \
                CASE WHEN k <= e.going THEN 'going' ELSE 'interested' END, k % 5 <> 0, e.made, e.made \
         FROM (SELECT id, created_at + interval '1 day' AS made, \
                      least(coalesce(capacity, 100000), greatest(1, {users} / (40 + id::int % 200)), 300) AS going, \
                      greatest(1, least(200, {users} / (60 + id::int % 300))) AS interested \
               FROM events WHERE title <> {full} \
                 AND (club_id IS NULL OR club_id IN (SELECT id FROM clubs WHERE visibility = 'public'))) AS e \
         CROSS JOIN LATERAL generate_series(1, e.going + e.interested) AS k \
         ON CONFLICT DO NOTHING"
    )
    .statement()
    .await?;
    // A private club's events are only seen, so only answered, by its members.
    db::query!(
        "INSERT INTO event_rsvps (event_id, user_id, status, created_at, updated_at) \
         SELECT e.id, m.user_id, CASE WHEN m.n <= coalesce(e.capacity, 100000) - 1 THEN 'going' ELSE 'interested' END, \
                e.created_at + interval '1 day', e.created_at + interval '1 day' \
         FROM events e JOIN clubs c ON c.id = e.club_id AND c.visibility = 'private' \
         CROSS JOIN LATERAL (SELECT user_id, row_number() OVER (ORDER BY user_id) AS n FROM club_members \
                             WHERE club_id = c.id AND user_id <> 1 ORDER BY user_id LIMIT 40) AS m \
         ON CONFLICT DO NOTHING"
    )
    .statement()
    .await?;
    db::query!(
        "INSERT INTO event_rsvps (event_id, user_id, status, created_at, updated_at) \
         SELECT e.id, 7 + k, 'going', e.created_at, e.created_at FROM events e \
         CROSS JOIN LATERAL generate_series(1, least(e.capacity, greatest({users} - 7, 1))) AS k \
         WHERE e.title = {full} ON CONFLICT DO NOTHING"
    )
    .statement()
    .await?;
    // The demo fan: going to the cosplay day and the retro night (a member there), interested in
    // the karaoke night, with reminders off for one. Places are freed first so no capacity is
    // passed.
    for (title, status, remind) in [
        ("Cosplay day at the riverside park", "going", true),
        ("Retro night: 80s OVA double bill", "going", false),
        ("Opening songs karaoke night", "interested", true),
    ] {
        db::query!(
            "WITH e AS (SELECT id, capacity FROM events WHERE title = {title}), \
                  freed AS ( \
                      DELETE FROM event_rsvps r USING e \
                      WHERE r.event_id = e.id AND r.user_id <> 1 AND r.status = 'going' AND {status} = 'going' \
                        AND e.capacity IS NOT NULL \
                        AND (SELECT count(*) FROM event_rsvps x WHERE x.event_id = e.id AND x.status = 'going') >= e.capacity \
                        AND r.user_id = (SELECT max(user_id) FROM event_rsvps y WHERE y.event_id = e.id AND y.status = 'going')) \
             INSERT INTO event_rsvps (event_id, user_id, status, remind, created_at, updated_at) \
             SELECT id, 1, {status}, {remind}, now() AT TIME ZONE 'UTC', now() AT TIME ZONE 'UTC' FROM e \
             ON CONFLICT (event_id, user_id) DO UPDATE SET status = EXCLUDED.status, remind = EXCLUDED.remind"
        )
        .statement()
        .await?;
    }
    db::query!(
        "UPDATE events e SET going_count = coalesce(a.going, 0), interested_count = coalesce(a.interested, 0) \
         FROM (SELECT event_id, count(*) FILTER (WHERE status = 'going') AS going, \
                      count(*) FILTER (WHERE status = 'interested') AS interested \
               FROM event_rsvps GROUP BY event_id) AS a WHERE a.event_id = e.id"
    )
    .statement()
    .await?;

    // The cancelled one and the one staff suspended. (The past one is past by its date.)
    for Themed { title, state, .. } in THEMED_EVENTS {
        match state {
            "cancelled" => {
                db::query!(
                    "UPDATE events SET cancelled_at = (now() AT TIME ZONE 'UTC') - interval '2 days' WHERE title = {title}"
                )
                .statement()
                .await?;
            }
            "suspended" => {
                db::query!(
                    "UPDATE events SET suspended_at = (now() AT TIME ZONE 'UTC') - interval '1 day', \
                            suspended_by = {moderator}, suspension_reason = 'Streams pirated episodes.' \
                     WHERE title = {title}"
                )
                .statement()
                .await?;
            }
            _ => {}
        }
    }

    let counts = db::query!(
        "SELECT (SELECT count(*) FROM events), \
                (SELECT count(*) FROM event_rsvps WHERE status = 'going'), \
                (SELECT count(*) FROM event_rsvps WHERE status = 'interested'), \
                (SELECT count(*) FROM events WHERE capacity IS NOT NULL AND going_count >= capacity)"
    )
    .select_one_as::<(i64, i64, i64, i64)>()
    .await?
    .unwrap_or_default();

    Ok(Events {
        events: counts.0 as u64,
        going: counts.1 as u64,
        interested: counts.2 as u64,
        full: counts.3 as u64,
    })
}
