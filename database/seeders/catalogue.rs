//! An invented anime catalogue: series, episodes and fans' watchlists. Every title, studio and
//! synopsis is made up, so the repository carries nobody else's work. Each series is generated
//! purely from its id, so the watchlist generator knows a series' episode count without a query.

use std::fmt::Write as _;

use laravel::db::{self, sqlx::Postgres};
use laravel::time::Timestamp;

use super::fans::{Rng, slices};

const EPOCH: i64 = 1_796_083_200; // 2026-12-01 00:00:00 UTC, the same moment fans count from
const WEEK: i64 = 7 * 24 * 60 * 60;

#[rustfmt::skip]
const FIRST: &[(&str, &str)] = &[
    ("Starfall", "星降り"), ("Moonlit", "月明かり"), ("Neon", "ネオン"), ("Paper", "紙"), ("Crimson", "紅"),
    ("Silent", "静かな"), ("Lantern", "提灯"), ("Thunder", "雷"), ("Velvet", "ベルベット"), ("Iron", "鉄"),
    ("Summer", "夏"), ("Winter", "冬"), ("Hidden", "隠された"), ("Last", "最後の"), ("Little", "小さな"),
    ("Electric", "電気"), ("Wandering", "さまよう"), ("Glass", "ガラス"), ("Midnight", "真夜中"), ("Golden", "黄金"),
    ("Clockwork", "からくり"), ("Ocean", "海"), ("Rooftop", "屋上"), ("Blossom", "花"),
];

#[rustfmt::skip]
const SECOND: &[(&str, &str)] = &[
    ("Academy", "学園"), ("Ronin", "浪人"), ("Kitchen", "台所"), ("Railway", "鉄道"), ("Detectives", "探偵団"),
    ("Orchestra", "楽団"), ("Garden", "庭"), ("Kingdom", "王国"), ("Express", "特急"), ("Diaries", "日記"),
    ("Hunters", "狩人"), ("Bakery", "パン屋"), ("Shrine", "神社"), ("Arcade", "ゲームセンター"), ("Signal", "シグナル"),
    ("Club", "部"), ("Witches", "魔女たち"), ("Pilots", "パイロット"), ("Courier", "配達人"), ("Ghosts", "幽霊"),
    ("Idols", "アイドル"), ("Swordsmith", "刀鍛冶"), ("Lighthouse", "灯台"), ("Librarian", "司書"),
];

/// Sequel and spin-off suffixes. Each pair of words appears once plain, then once with each of these.
const SEQUELS: &[(&str, &str)] = &[
    (" II", " II"),
    (": Encore", " アンコール"),
    (" Zero", " ゼロ"),
    (": Gaiden", " 外伝"),
    (" Next", " ネクスト"),
];

#[rustfmt::skip]
const STUDIOS: &[&str] = &[
    "Studio Kirin Ink", "Paper Lantern Works", "Hoshizora Animation", "Tidewater Pictures", "Studio Komorebi",
    "Nightshift Frames", "Red Pencil Studio", "Mugen Cel", "Blue Hour Animation", "Studio Origami",
];

#[rustfmt::skip]
const PHRASES: &[&str] = &[
    "The First Snow", "A Promise on the Roof", "Rain Before the Festival", "The Letter Nobody Sent", "Shortcut Through the Shrine",
    "Overtime at Midnight", "The Comet Returns", "A Quiet Rival", "Lanterns on the River", "The Station After the Last",
    "Two Tickets", "Sparks in the Workshop", "What the Mirror Kept", "Summer Homework", "The Long Way Home",
    "A Song for Nobody", "Echoes in the Library", "The Storm Inside", "Breakfast for Ten", "Under the Same Sky",
    "Last Train to the Coast", "A Map Drawn in Chalk", "Fireworks, Postponed", "The Rival's Notebook", "Where the Signal Ends",
    "One More Round", "Counting Stars Twice", "The Borrowed Umbrella", "Tea at the Old Observatory", "Everything We Didn't Say",
];

const GENRE_SETS: &[&[&str]] = &[
    &["Shonen", "Fantasy"],
    &["Slice of life", "Comedy"],
    &["Mecha", "Sci-fi"],
    &["Romance", "Shojo"],
    &["Mystery", "Seinen"],
    &["Sports", "Shonen"],
    &["Music and idols", "Slice of life"],
    &["Horror", "Mystery"],
    &["Isekai", "Fantasy", "Comedy"],
    &["Josei", "Romance"],
];

/// Everything about one generated series, derived from its id alone.
#[derive(Debug, Clone)]
pub struct SeriesSpec {
    pub id: u64,
    pub title: String,
    pub native: String,
    pub slug: String,
    pub format: &'static str,
    pub status: &'static str,
    pub season: &'static str,
    pub year: i32,
    pub studio: &'static str,
    pub genres: &'static [&'static str],
    pub episodes: i32,
    pub first_aired: i64,
}

impl SeriesSpec {
    pub fn generate(id: u64, seed: u64) -> Self {
        let mut rng = Rng::new(seed ^ id.wrapping_mul(0xA24B_AED4_963E_E407));
        let combos = (FIRST.len() * SECOND.len()) as u64;
        // Neighbouring ids change both words, so the most popular series (the lowest ids)
        // don't all start with the same one. For a fixed first word, `index / FIRST.len()` takes
        // every value once, so every pair is still used exactly once.
        let index = (id - 1) % combos;
        let first_word = index % FIRST.len() as u64;
        let second_word = (index / FIRST.len() as u64 + 7 * first_word) % SECOND.len() as u64;
        let (first, second) = (FIRST[first_word as usize], SECOND[second_word as usize]);
        // Block 0 holds the originals; each later block gives every pair one sequel. Rotating the
        // suffix by pair keeps a run of neighbouring ids from all ending in the same word.
        let block = (id - 1) / combos;
        let variants = SEQUELS.len() as u64 + 1;
        let sequel = match block % variants {
            0 => ("", ""),
            variant => SEQUELS[((variant - 1 + index) % SEQUELS.len() as u64) as usize],
        };
        let round = block / variants;
        let suffix = if round > 0 {
            format!(" {}", round + 1)
        } else {
            String::new()
        };

        let title = format!("{} {}{}{}", first.0, second.0, sequel.0, suffix);
        let native = format!("{}{}{}{}", first.1, second.1, sequel.1, suffix);
        let slug = slugify(&title);

        let format = match rng.below(10) {
            _ if id == 1 => "tv",
            0 => "movie",
            1 => "ova",
            2 => "ona",
            _ => "tv",
        };
        let episodes = match format {
            _ if id == 1 => 24,
            "movie" => 1,
            "ova" => 2 + rng.below(5) as i32,
            _ => [12, 12, 13, 24, 25, 11, 10][rng.below(7) as usize],
        };
        // Series start up to eight years back, and a few haven't started yet. Starfall Academy,
        // the one the docs walk through, is mid-season: its newest episodes are still covered.
        let first_aired = if id == 1 {
            EPOCH - 20 * WEEK
        } else {
            EPOCH - (rng.below(8 * 52) as i64 - 4) * WEEK
        };
        let last_aired = first_aired + i64::from(episodes - 1) * WEEK;
        let status = if first_aired > EPOCH {
            "upcoming"
        } else if last_aired > EPOCH {
            "airing"
        } else {
            "finished"
        };
        let started = Timestamp::from_second(first_aired).unwrap_or(Timestamp::UNIX_EPOCH);
        let month: i32 = started.strftime("%-m").to_string().parse().unwrap_or(1);
        let season = match month {
            1..=3 => "winter",
            4..=6 => "spring",
            7..=9 => "summer",
            _ => "fall",
        };
        let year: i32 = started.strftime("%Y").to_string().parse().unwrap_or(2026);

        SeriesSpec {
            id,
            title,
            native,
            slug: if id == 1 { slug } else { format!("{slug}-{id}") },
            format,
            status,
            season,
            year,
            studio: STUDIOS[rng.below(STUDIOS.len() as u64) as usize],
            genres: GENRE_SETS[rng.below(GENRE_SETS.len() as u64) as usize],
            episodes,
            first_aired,
        }
    }

    fn synopsis(&self) -> String {
        let genre = self.genres.join(" and ").to_lowercase();
        let length = match self.episodes {
            1 => "A single film".to_owned(),
            count => format!("{count} episodes"),
        };
        let (title, studio) = (&self.title, self.studio);

        match self.id % 4 {
            0 => format!(
                "{studio} adapts an original story: {title} follows a small group whose ordinary week turns \
                 strange. {length} of {genre}, with the kind of last episode people argue about for years."
            ),
            1 => format!(
                "Nobody in {title} asked to be a hero. {length} of {genre} from {studio}, told one quiet \
                 evening at a time until it suddenly isn't quiet at all."
            ),
            2 => format!(
                "{studio}'s {title} starts with a promise made at the end of summer. {length} of {genre}, \
                 and fans still trade theories about the final scene."
            ),
            _ => format!(
                "In {title}, two rivals share one tiny workshop and a deadline neither can miss. \
                 {length} of {genre} from {studio}, drawn with real care."
            ),
        }
    }
}

/// Replaces the catalogue with `count` series and their episodes.
pub async fn seed_series(count: u64, seed: u64) -> laravel::Result<(u64, u64)> {
    let connection = db::default_connection_for::<Postgres>()?;
    connection
        .query("TRUNCATE series RESTART IDENTITY CASCADE")
        .statement()
        .await?;

    let mut series_rows = String::new();
    let mut episode_rows = String::new();
    let mut episode_total = 0u64;

    for id in 1..=count {
        let spec = SeriesSpec::generate(id, seed);
        let genres = serde_json::to_string(spec.genres).unwrap_or_else(|_| "[]".into());
        let now = timestamp(EPOCH);

        let _ = writeln!(
            series_rows,
            "{id}\t{slug}\t{title}\t{native}\t{synopsis}\t{format}\t{status}\t{season}\t{year}\t{studio}\t{genres}\t{episodes}\t30\t0\t{now}\t{now}",
            slug = spec.slug,
            title = spec.title,
            native = spec.native,
            synopsis = spec.synopsis(),
            format = spec.format,
            status = spec.status,
            season = spec.season,
            year = spec.year,
            studio = spec.studio,
            episodes = spec.episodes,
        );

        for number in 1..=spec.episodes {
            let aired = spec.first_aired + i64::from(number - 1) * WEEK;
            let aired = if aired <= EPOCH {
                timestamp(aired)
            } else {
                "\\N".to_owned()
            };
            let phrase = episode_title(id, number);
            let _ = writeln!(episode_rows, "{id}\t{number}\t{phrase}\t{aired}\t24\t{now}\t{now}");
            episode_total += 1;
        }
    }

    let mut native = connection.acquire().await?;
    let mut copy = native
        .copy_in_raw(
            "COPY series (id, slug, title, title_native, synopsis, format, status, season, year, studio, genres, \
             episodes_count, spoiler_window_days, watchers_count, created_at, updated_at) FROM STDIN",
        )
        .await?;
    copy.send(series_rows.as_bytes()).await?;
    copy.finish().await?;

    let mut copy = native
        .copy_in_raw(
            "COPY episodes (series_id, number, title, aired_at, duration_minutes, created_at, updated_at) FROM STDIN",
        )
        .await?;
    copy.send(episode_rows.as_bytes()).await?;
    copy.finish().await?;
    drop(native);

    connection
        .query("SELECT setval(pg_get_serial_sequence('series', 'id'), (SELECT max(id) FROM series))")
        .statement()
        .await?;

    Ok((count, episode_total))
}

/// An episode's title. 7 shares no factor with the 30 phrases, so no series repeats a title
/// within its first 30 episodes.
pub fn episode_title(series_id: u64, number: i32) -> &'static str {
    PHRASES[((series_id + number as u64 * 7) % PHRASES.len() as u64) as usize]
}

/// About `per_fan` watchlist entries for every fan, skewed so a few series are hugely popular.
pub async fn seed_watchlists(users: u64, series: u64, per_fan: u64, workers: usize, seed: u64) -> laravel::Result<u64> {
    let connection = db::default_connection_for::<Postgres>()?;
    let episodes: Vec<i32> = (1..=series).map(|id| SeriesSpec::generate(id, seed).episodes).collect();
    let episodes = std::sync::Arc::new(episodes);
    let mut running = Vec::new();

    for (worker, range) in slices(users, workers.clamp(1, 32)).into_iter().enumerate() {
        let mut native = connection.acquire().await?;
        let episodes = episodes.clone();
        let stream = seed.wrapping_add(104_729) ^ (worker as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);

        running.push(laravel::task::spawn(async move {
            let mut rng = Rng::new(stream);
            let mut written = 0u64;
            let mut start = range.start;

            while start < range.end {
                let end = (start + 2_000).min(range.end);
                let rows = watchlist_rows(start..end, &episodes, per_fan, &mut rng);
                written += rows.lines().count() as u64;

                let mut copy = native
                    .copy_in_raw(
                        "COPY watchlist_entries (user_id, series_id, status, progress, score, created_at, updated_at) FROM STDIN",
                    )
                    .await?;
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

    connection
        .query(
            "UPDATE series SET watchers_count = counts.n FROM \
             (SELECT series_id, count(*) AS n FROM watchlist_entries GROUP BY series_id) AS counts \
             WHERE series.id = counts.series_id",
        )
        .statement()
        .await?;
    Ok(total)
}

/// Watchlist rows for fans with zero-based ids in `fans`. `episodes[i]` is series `i + 1`'s count.
pub fn watchlist_rows(fans: std::ops::Range<u64>, episodes: &[i32], per_fan: u64, rng: &mut Rng) -> String {
    let series = episodes.len() as u64;
    let mut out = String::new();
    let mut chosen: Vec<u64> = Vec::new();

    for index in fans {
        let user = index + 1;
        if user == 1 {
            demo_watchlist(&mut out, episodes);
            continue;
        }
        let count = rng.below(per_fan * 2 + 1).min(series);
        chosen.clear();

        while (chosen.len() as u64) < count {
            let unit = (rng.next_u64() >> 11) as f64 / (1u64 << 53) as f64;
            let pick = ((unit * unit * unit) * series as f64) as u64 + 1;

            if pick <= series && !chosen.contains(&pick) {
                chosen.push(pick);
            }
        }

        for series_id in &chosen {
            let total = episodes[*series_id as usize - 1];
            let (status, progress) = match rng.below(20) {
                0..=6 => ("completed", total),
                7..=12 => ("watching", 1 + rng.below(total.max(1) as u64) as i32),
                13..=17 => ("planned", 0),
                18 => ("paused", rng.below((total / 2).max(1) as u64) as i32),
                _ => ("dropped", rng.below((total / 2).max(1) as u64) as i32),
            };
            let score = if status == "completed" && rng.chance(0.6) {
                (5 + rng.below(6)).to_string()
            } else {
                "\\N".to_owned()
            };
            let at = timestamp(EPOCH - rng.below(365 * 24 * 60 * 60) as i64);

            let _ = writeln!(out, "{user}\t{series_id}\t{status}\t{progress}\t{score}\t{at}\t{at}");
        }
    }

    out
}

/// The demo account's list is written by hand, so the docs' walkthrough always finds Starfall
/// Academy half-watched (its three newest episodes still covered) and every status on show.
/// A progress of `-1` means the whole series.
const DEMO_WATCHLIST: &[(u64, &str, i32, Option<u8>)] = &[
    (1, "watching", 18, None),
    (2, "completed", -1, Some(9)),
    (3, "completed", -1, Some(8)),
    (4, "watching", 5, None),
    (5, "planned", 0, None),
    (6, "paused", 3, None),
    (8, "completed", -1, None),
    (10, "dropped", 2, None),
    (12, "planned", 0, None),
];

fn demo_watchlist(out: &mut String, episodes: &[i32]) {
    for &(series_id, status, progress, score) in DEMO_WATCHLIST {
        let Some(&total) = episodes.get(series_id as usize - 1) else {
            continue;
        };
        // A paused or dropped series stops short of the end; a watch that reaches it is complete.
        let progress = match (status, progress) {
            (_, -1) => total,
            ("paused" | "dropped", progress) => progress.min(total - 1).max(0),
            (_, progress) => progress.min(total),
        };
        let status = if status == "watching" && progress >= total {
            "completed"
        } else {
            status
        };
        let score = score.map_or_else(|| "\\N".to_owned(), |score| score.to_string());
        let at = timestamp(EPOCH - series_id as i64 * 86_400);

        let _ = writeln!(out, "1\t{series_id}\t{status}\t{progress}\t{score}\t{at}\t{at}");
    }
}

fn slugify(title: &str) -> String {
    title
        .to_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect::<String>()
        .split('-')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

fn timestamp(seconds: i64) -> String {
    Timestamp::from_second(seconds)
        .map(|moment| moment.strftime("%Y-%m-%d %H:%M:%S").to_string())
        .unwrap_or_else(|_| "2026-12-01 00:00:00".into())
}
