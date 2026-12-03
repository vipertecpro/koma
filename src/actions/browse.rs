//! Browse: the catalogue as one list with seven ways in. Every link in the menu is `/series` with
//! query parameters, so the website, the API and the app share this one query.
//!
//! An absent filter adds no SQL at all, rather than `({x} = '' OR ...)`: each list the menu
//! offers is then a small, fixed statement Postgres plans once and keeps, and each can walk the
//! one index that matches its order. Values the menu doesn't offer are ignored, so an old or
//! mistyped link shows the unfiltered list instead of an error or an empty page.

use laravel::db::{self, col};
use serde::Serialize;
use serde_json::{Value, json};

use crate::http::resources::SeriesCard;
use crate::models::Series;
use crate::support::genres::CATALOGUE_GENRES;

pub const PER_PAGE: u32 = 24;
/// 3,000 series is 125 pages; anything past this is a script.
pub const LAST_PAGE: u32 = 200;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Sort {
    #[default]
    Popular,
    Newest,
    Added,
    Title,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Tv,
    Movie,
    Ova,
    Ona,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Airing,
    Finished,
    Upcoming,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Origin {
    Jp,
    Cn,
    Kr,
}

impl Sort {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "popular" => Some(Sort::Popular),
            "newest" => Some(Sort::Newest),
            "added" => Some(Sort::Added),
            "title" => Some(Sort::Title),
            _ => None,
        }
    }
}

impl Format {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "tv" => Some(Format::Tv),
            "movie" => Some(Format::Movie),
            "ova" => Some(Format::Ova),
            "ona" => Some(Format::Ona),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Format::Tv => "tv",
            Format::Movie => "movie",
            Format::Ova => "ova",
            Format::Ona => "ona",
        }
    }
}

impl Status {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "airing" => Some(Status::Airing),
            "finished" => Some(Status::Finished),
            "upcoming" => Some(Status::Upcoming),
            _ => None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Status::Airing => "airing",
            Status::Finished => "finished",
            Status::Upcoming => "upcoming",
        }
    }
}

impl Origin {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "jp" => Some(Origin::Jp),
            "cn" => Some(Origin::Cn),
            "kr" => Some(Origin::Kr),
            _ => None,
        }
    }

    /// The `series.country` value.
    fn code(self) -> &'static str {
        match self {
            Origin::Jp => "JP",
            Origin::Cn => "CN",
            Origin::Kr => "KR",
        }
    }
}

/// What the reader asked for, with anything the menu doesn't offer already dropped.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Browse {
    pub sort: Sort,
    pub genre: Option<&'static str>,
    pub format: Option<Format>,
    pub status: Option<Status>,
    pub origin: Option<Origin>,
    /// `a` to `z`, or `0` for titles that start with anything else. Picking a letter means A to
    /// Z order.
    pub letter: Option<char>,
    pub q: Option<String>,
    #[serde(skip)]
    pub page: u32,
}

/// The query string, from the website or the API. Each field only has to be short; what it means
/// is decided by `parse`, which drops anything the menu doesn't offer.
#[laravel::query]
pub struct BrowseQuery {
    #[default]
    #[validate(max_length(20))]
    sort: String,
    #[default]
    #[validate(max_length(40))]
    genre: String,
    #[default]
    #[validate(max_length(20))]
    format: String,
    #[default]
    #[validate(max_length(20))]
    status: String,
    #[default]
    #[validate(max_length(20))]
    origin: String,
    #[default]
    #[validate(max_length(20))]
    letter: String,
    #[default]
    #[validate(max_length(100))]
    q: String,
    /// Past the last page falls back to the first, as a mistyped number would.
    #[default = 1]
    #[validate(min_value(1), max_value(200))]
    page: u32,
}

impl BrowseQuery {
    pub fn parse(&self) -> Browse {
        let letter = match self.letter.as_bytes() {
            [byte] if byte.is_ascii_alphabetic() || *byte == b'0' => Some(char::from(byte.to_ascii_lowercase())),
            _ => None,
        };
        let q = self.q.trim();

        Browse {
            sort: match letter {
                Some(_) => Sort::Title,
                None => Sort::parse(&self.sort).unwrap_or_default(),
            },
            genre: CATALOGUE_GENRES
                .iter()
                .copied()
                .find(|genre| genre.eq_ignore_ascii_case(&self.genre)),
            format: Format::parse(&self.format),
            status: Status::parse(&self.status),
            origin: Origin::parse(&self.origin),
            letter,
            q: (q.chars().count() >= 2).then(|| q.to_owned()),
            page: self.page.clamp(1, LAST_PAGE),
        }
    }
}

/// One page of a list.
#[derive(Serialize)]
pub struct Listing {
    pub series: Vec<SeriesCard>,
    pub page: u32,
    pub has_more: bool,
}

pub async fn list(browse: &Browse) -> laravel::Result<Listing> {
    let query = query(browse);
    let rows: Vec<Series> = query
        .limit(u64::from(PER_PAGE) + 1)
        .offset(u64::from(browse.page.saturating_sub(1) * PER_PAGE))
        .get()
        .await?;
    let has_more = rows.len() > PER_PAGE as usize && browse.page < LAST_PAGE;

    Ok(Listing {
        series: rows.iter().take(PER_PAGE as usize).map(SeriesCard::from).collect(),
        page: browse.page,
        has_more,
    })
}

/// The statement for a list, before paging. Public so tests and the docs can show the SQL each
/// list sends.
pub fn query(browse: &Browse) -> db::Builder {
    let query = narrowed(db::table("series"), browse).when_some(browse.letter, |query, letter| {
        query.filter(col("title_initial").eq(letter.to_string()))
    });
    match browse.sort {
        Sort::Popular => query.order_by(col("watchers_count").desc()).order_by("id"),
        Sort::Newest => {
            let query = query.filter(col("premiered_on").is_not_null());
            // What has started, newest first: an upcoming series has a date, but nothing to watch
            // yet. Asking for a status, Upcoming included, overrides that.
            let query = if browse.status.is_none() {
                query.filter(col("status").ne("upcoming"))
            } else {
                query
            };
            query.order_by(col("premiered_on").desc()).order_by(col("id").desc())
        }
        Sort::Added => query.order_by(col("created_at").desc()).order_by(col("id").desc()),
        Sort::Title => query.order_by("title_initial").order_by("title_sort").order_by("id"),
    }
}

/// How many series each letter holds under the other filters, for A to Z's letter row. Letters
/// with none are left out, so the page can disable them.
pub async fn letters(browse: &Browse) -> laravel::Result<Vec<Value>> {
    #[derive(db::FromRow)]
    struct Count {
        title_initial: String,
        count: i64,
    }

    let counts: Vec<Count> = narrowed(db::table("series"), browse)
        .select(("title_initial", col("*").count().alias("count")))
        .group_by(["title_initial"])
        .order_by("title_initial")
        .get()
        .await?;

    Ok(counts
        .into_iter()
        .map(|count| json!({ "letter": count.title_initial, "count": count.count }))
        .collect())
}

/// The filters every list shares; the order and the letter are added by the caller.
fn narrowed(query: db::Builder, browse: &Browse) -> db::Builder {
    query
        // Written out rather than `json_contains`, which wraps the test in `coalesce(...)` and so
        // can't use the GIN index on `genres`.
        .when_some(browse.genre.map(|genre| json!([genre]).to_string()), |query, genre| {
            query.filter(db::raw!("genres @> {genre}::jsonb"))
        })
        .when_some(browse.format, |query, format| {
            query.filter(col("format").eq(format.as_str()))
        })
        .when_some(browse.status, |query, status| {
            query.filter(col("status").eq(status.as_str()))
        })
        .when_some(browse.origin, |query, origin| {
            query.filter(col("country").eq(origin.code()))
        })
        .when_some(browse.q.as_deref().map(title_pattern), |query, pattern| {
            query.filter(db::raw!("lower(title) LIKE {pattern}"))
        })
}

/// A `LIKE` pattern matching titles that contain `q`, with `%`, `_` and `\` matched literally.
/// The trigram index on `lower(title)` serves it.
pub fn title_pattern(q: &str) -> String {
    let q = q.trim().to_lowercase();
    format!("%{}%", q.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"))
}

/// The menu, for the header on the website and the Browse screen in the app.
pub fn menu() -> Value {
    json!({
        "lists": [
            { "label": "Popular", "query": {} },
            { "label": "Newest", "query": { "sort": "newest" } },
            { "label": "Ongoing", "query": { "status": "airing" } },
            { "label": "Recently added", "query": { "sort": "added" } },
            { "label": "A to Z", "query": { "sort": "title" } },
        ],
        "formats": [
            { "value": "tv", "label": "TV" },
            { "value": "movie", "label": "Movies" },
            { "value": "ova", "label": "OVA" },
            { "value": "ona", "label": "ONA" },
        ],
        "origins": [
            { "value": "jp", "label": "Anime", "hint": "Japan" },
            { "value": "cn", "label": "Donghua", "hint": "China" },
            { "value": "kr", "label": "Aeni", "hint": "Korea" },
        ],
        "statuses": [
            { "value": "airing", "label": "Ongoing" },
            { "value": "upcoming", "label": "Upcoming" },
            { "value": "finished", "label": "Finished" },
        ],
        "genres": CATALOGUE_GENRES,
    })
}
