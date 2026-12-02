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
}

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

/// Replaces every user with `total` generated fans, split across `workers` connections.
/// `password` is an already-hashed password that every generated fan shares.
pub async fn seed_users(total: u64, workers: usize, seed: u64, password: &str) -> laravel::Result<Report> {
    let workers = workers.clamp(1, 32);
    let connection = db::default_connection_for::<Postgres>()?;

    connection
        .query("TRUNCATE users, sessions RESTART IDENTITY")
        .statement()
        .await?;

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
    connection.query("ANALYZE users").statement().await?;

    Ok(Report { users: total, workers })
}

const COPY_USERS: &str =
    "COPY users (id, name, handle, email, bio, email_verified_at, password, created_at, updated_at) FROM STDIN";

/// Builds rows in Postgres `COPY` text format: tab-separated columns, `\N` for null.
pub fn user_rows(ids: std::ops::Range<u64>, rng: &mut Rng, password: &str) -> String {
    let mut out = String::with_capacity((ids.end - ids.start) as usize * 180);

    for id in ids {
        let fan = Fan::generate(id + 1, rng);
        let bio = fan.bio.unwrap_or("\\N");

        let _ = writeln!(
            out,
            "{id}\t{name}\t{handle}\t{email}\t{bio}\t{joined}\t{password}\t{joined}\t{joined}",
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
                bio: Some("The account the README logs in with."),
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
