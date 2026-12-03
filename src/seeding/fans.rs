//! The seeding engine for showcase-size data.
//!
//! Factories insert one row per query, which is right for tests and wrong for a million fans.
//! This engine builds rows in Rust and streams them to Postgres with `COPY`, over several
//! connections at once. Each worker gets its own slice of ids and its own random stream derived
//! from the seed, so the same seed always produces the same rows, whatever order the workers
//! finish in.

use std::fmt::Write as _;

use laravel::db::{self, sqlx::Postgres};
use laravel::time::Timestamp;

use super::names::{BIOS, FAMILY, GIVEN};

/// How much data to generate. `dev` is for everyday work, `showcase` is what the benchmarks use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Profile {
    Dev,
    Showcase,
}

impl Profile {
    pub fn users(self) -> u64 {
        match self {
            Profile::Dev => 2_000,
            Profile::Showcase => 1_000_000,
        }
    }

    pub fn series(self) -> u64 {
        match self {
            Profile::Dev => 300,
            Profile::Showcase => 3_000,
        }
    }

    /// The average number of series on each fan's watchlist.
    pub fn watchlist_per_fan(self) -> u64 {
        20
    }

    /// The average number of posts each fan has written. Most write none; a few write dozens.
    pub fn posts_per_fan(self) -> f64 {
        match self {
            Profile::Dev => 3.0,
            Profile::Showcase => 0.5,
        }
    }

    /// The average number of comments under each post, before replies. Most posts get none or a
    /// few; one in five hundred becomes a long conversation.
    pub fn comments_per_post(self) -> f64 {
        match self {
            Profile::Dev => 3.0,
            Profile::Showcase => 1.0,
        }
    }

    /// The average number of people each fan follows.
    pub fn follows_per_fan(self) -> u64 {
        match self {
            Profile::Dev => 20,
            Profile::Showcase => 25,
        }
    }
}

/// Seeded staff, one per role, so every Desk permission can be tried. All share the demo password.
pub const STAFF: &[(u64, &str)] = &[
    (1, "owner"),
    (2, "admin"),
    (3, "moderator"),
    (4, "support"),
    (5, "catalogue"),
    (6, "analyst"),
];

/// Seeded accounts all share this password; hashing a million bcrypt passwords would take hours.
pub const PASSWORD: &str = "password";

/// The demo account readers log in with once accounts exist. It's always row 1.
pub const DEMO_EMAIL: &str = "demo@koma.test";
pub const DEMO_HANDLE: &str = "demo";

/// Generated timestamps count back from a fixed moment, so every machine gets identical rows...
const EPOCH: i64 = 1_796_083_200; // 2026-12-01 00:00:00 UTC
const THREE_YEARS: u64 = 3 * 365 * 24 * 60 * 60;

/// Rows per `COPY` batch. Big enough to keep Postgres busy, small enough to keep memory flat.
const BATCH: u64 = 50_000;

#[derive(Debug)]
pub struct Report {
    pub users: u64,
    pub workers: usize,
}

/// Empties `users` and every table that points at it. Run it before dropping indexes: `CASCADE`
/// finds those tables through their foreign keys.
pub async fn clear() -> laravel::Result<()> {
    db::default_connection_for::<Postgres>()?
        .query("TRUNCATE users, sessions RESTART IDENTITY CASCADE")
        .statement()
        .await?;

    Ok(())
}

/// Writes `total` generated fans, split across `workers` connections. `password` is an
/// already-hashed password that every generated fan shares.
pub async fn seed_users(total: u64, workers: usize, seed: u64, password: &str) -> laravel::Result<Report> {
    let workers = workers.clamp(1, 32);
    let connection = db::default_connection_for::<Postgres>()?;
    let mut running = Vec::new();

    for (worker, range) in slices(total, workers).into_iter().enumerate() {
        let mut native = connection.acquire().await?;
        let password = password.to_owned();
        let stream = seed ^ (worker as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);

        running.push(laravel::task::spawn(async move {
            let mut rng = Rng::new(stream);
            let mut start = range.start;

            while start < range.end {
                let end = (start + BATCH).min(range.end);
                let rows = user_rows(start..end, &mut rng, &password);

                let mut copy = native.copy_in_raw(COPY_USERS).await?;
                copy.send(rows.as_bytes()).await?;
                copy.finish().await?;

                start = end;
            }

            Ok::<_, db::sqlx::Error>(())
        }));
    }

    for worker in running {
        worker.await??;
    }

    connection
        .query("SELECT setval(pg_get_serial_sequence('users', 'id'), (SELECT max(id) FROM users))")
        .statement()
        .await?;

    Ok(Report { users: total, workers })
}

/// Gives the seeded staff accounts their roles.
pub async fn seed_staff() -> laravel::Result<()> {
    let connection = db::default_connection_for::<Postgres>()?;

    for (id, role) in STAFF {
        connection
            .query("INSERT INTO role_user (user_id, role_id) SELECT $1, id FROM roles WHERE slug = $2 ON CONFLICT DO NOTHING")
            .bind(*id as i64)
            .bind(*role)
            .statement()
            .await?;
    }

    Ok(())
}

/// Generates about `per_fan` follows for every fan, skewed so a few accounts get very popular,
/// as on any real network. Followers are split across workers by id, so no two workers can
/// write the same pair. The counters are set from the rows afterwards.
pub async fn seed_follows(users: u64, per_fan: u64, workers: usize, seed: u64) -> laravel::Result<u64> {
    let workers = workers.clamp(1, 32);
    let connection = db::default_connection_for::<Postgres>()?;
    let mut running = Vec::new();

    for (worker, range) in slices(users, workers).into_iter().enumerate() {
        let mut native = connection.acquire().await?;
        let stream = seed.wrapping_add(7_919) ^ (worker as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);

        running.push(laravel::task::spawn(async move {
            let mut rng = Rng::new(stream);
            let mut written = 0u64;
            let mut start = range.start;

            while start < range.end {
                let end = (start + BATCH / per_fan.max(1)).min(range.end).max(start + 1);
                let rows = follow_rows(start..end, users, per_fan, &mut rng);
                written += rows.lines().count() as u64;

                let mut copy = native.copy_in_raw(COPY_FOLLOWS).await?;
                copy.send(rows.as_bytes()).await?;
                copy.finish().await?;

                start = end;
            }

            Ok::<_, db::sqlx::Error>(written)
        }));
    }

    let mut total = 0;
    for worker in running {
        total += worker.await??;
    }

    // Both counters in one pass: every UPDATE writes a new version of the row, so two
    // statements would rewrite a million rows twice.
    connection
        .query(
            "UPDATE users SET followers_count = coalesce(fans.n, 0), following_count = coalesce(follows.n, 0) \
             FROM (SELECT followee_id AS id, count(*) AS n FROM follows GROUP BY followee_id) AS fans \
             FULL JOIN (SELECT follower_id AS id, count(*) AS n FROM follows GROUP BY follower_id) AS follows \
             ON follows.id = fans.id \
             WHERE users.id = coalesce(fans.id, follows.id)",
        )
        .statement()
        .await?;

    Ok(total)
}

const COPY_FOLLOWS: &str = "COPY follows (follower_id, followee_id, created_at) FROM STDIN";

/// Follow rows for the fans in `followers` (zero-based ids). Popularity follows a cube law: the
/// first fans by id collect most of the follows.
pub fn follow_rows(followers: std::ops::Range<u64>, users: u64, per_fan: u64, rng: &mut Rng) -> String {
    let mut out = String::with_capacity((followers.end - followers.start) as usize * per_fan as usize * 32);
    let mut chosen: Vec<u64> = Vec::with_capacity(per_fan as usize * 2);

    for index in followers {
        let follower = index + 1;
        let count = rng.below(per_fan * 2 + 1).min(users.saturating_sub(1));
        chosen.clear();

        while (chosen.len() as u64) < count {
            let unit = (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
            let followee = ((unit * unit * unit) * users as f64) as u64 + 1;

            if followee != follower && followee <= users && !chosen.contains(&followee) {
                chosen.push(followee);
            }
        }

        for followee in &chosen {
            let at = timestamp(EPOCH - rng.below(2 * 365 * 24 * 60 * 60) as i64);
            let _ = writeln!(out, "{follower}\t{followee}\t{at}");
        }
    }

    out
}

const COPY_USERS: &str = "COPY users (id, name, handle, email, bio, email_verified_at, onboarded_at, password, created_at, updated_at) FROM STDIN";

/// Builds rows in Postgres `COPY` text format: tab-separated columns, `\N` for null.
pub fn user_rows(ids: std::ops::Range<u64>, rng: &mut Rng, password: &str) -> String {
    let mut out = String::with_capacity((ids.end - ids.start) as usize * 180);

    for id in ids {
        let fan = Fan::generate(id + 1, rng);
        let bio = fan.bio.unwrap_or("\\N");

        let _ = writeln!(
            out,
            "{id}\t{name}\t{handle}\t{email}\t{bio}\t{joined}\t{joined}\t{password}\t{joined}\t{joined}",
            id = id + 1,
            name = fan.name,
            handle = fan.handle,
            email = fan.email,
            joined = fan.joined,
        );
    }

    out
}

/// One generated fan. Row 1 is always the demo account.
#[derive(Debug, PartialEq, Eq)]
pub struct Fan {
    pub name: String,
    pub handle: String,
    pub email: String,
    pub bio: Option<&'static str>,
    pub joined: String,
}

impl Fan {
    pub fn generate(id: u64, rng: &mut Rng) -> Self {
        let given = rng.pick(GIVEN);
        let family = rng.pick(FAMILY);
        let bio = rng.chance(0.6).then(|| rng.pick(BIOS));
        let joined = rng.below(THREE_YEARS) as i64;

        if id == 1 {
            return Fan {
                name: "Koma Demo".into(),
                handle: DEMO_HANDLE.into(),
                email: DEMO_EMAIL.into(),
                bio: Some("The account the README logs in with. Owner of The Desk."),
                joined: timestamp(EPOCH - joined),
            };
        }

        if let Some((_, role)) = STAFF.iter().find(|(staff_id, _)| *staff_id == id) {
            return Fan {
                name: format!("{} {}", given, "Staff"),
                handle: format!("staff.{role}"),
                email: format!("{role}@koma.test"),
                bio: Some("A seeded staff account for trying The Desk."),
                joined: timestamp(EPOCH - joined),
            };
        }

        // The id suffix keeps every handle unique without a lookup...
        let handle = format!("{}.{}.{}", slug(given), slug(family), base36(id));

        Fan {
            name: format!("{given} {family}"),
            email: format!("{handle}@fans.koma.test"),
            handle,
            bio,
            joined: timestamp(EPOCH - joined),
        }
    }
}

/// Splits `0..total` into `parts` contiguous, nearly equal ranges.
pub fn slices(total: u64, parts: usize) -> Vec<std::ops::Range<u64>> {
    let parts = parts.max(1) as u64;
    let size = total.div_ceil(parts);

    (0..parts)
        .map(|part| (part * size).min(total)..((part + 1) * size).min(total))
        .filter(|range| !range.is_empty())
        .collect()
}

/// SplitMix64: a tiny, fast, well-distributed generator. Deterministic for a given seed,
/// which matters more here than cryptographic strength.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    pub fn below(&mut self, bound: u64) -> u64 {
        self.next_u64() % bound.max(1)
    }

    pub fn pick<T: Copy>(&mut self, items: &[T]) -> T {
        items[self.below(items.len() as u64) as usize]
    }

    pub fn chance(&mut self, probability: f64) -> bool {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64 <= probability
    }
}

fn slug(part: &str) -> String {
    part.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

fn base36(mut value: u64) -> String {
    const DIGITS: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
    let mut out = Vec::new();

    loop {
        out.push(DIGITS[(value % 36) as usize]);
        value /= 36;

        if value == 0 {
            break;
        }
    }

    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

fn timestamp(seconds: i64) -> String {
    Timestamp::from_second(seconds)
        .map(|moment| moment.strftime("%Y-%m-%d %H:%M:%S").to_string())
        .unwrap_or_else(|_| "2026-12-01 00:00:00".into())
}
