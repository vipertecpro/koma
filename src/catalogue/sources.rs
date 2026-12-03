//! The three sources the importer reads, each cached under `storage/catalogue` so a second run
//! makes no requests at all. Every request names the importer in its User-Agent, as Wikimedia asks.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use laravel::http::client::{self, Backoff};
use laravel::prelude::*;
use laravel::stream::{self, StreamExt, TryStreamExt};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use tokio::io::AsyncWriteExt;

/// manami-project archived the database on 2026-07-04. cedya77's fork carries it on from that
/// final release, in the same format, with a new release every week.
const DATABASE_RELEASE: &str = "https://api.github.com/repos/cedya77/anime-offline-database/releases/latest";
const DATABASE_CACHE: &str = "cedya77-";
const SPARQL: &str = "https://query.wikidata.org/sparql";
const SUMMARY: &str = "https://en.wikipedia.org/api/rest_v1/page/summary/";

pub fn user_agent() -> String {
    std::env::var("CATALOGUE_USER_AGENT")
        .unwrap_or_else(|_| "KomaCatalogue/0.1 (open-source anime catalogue importer)".to_owned())
}

// ---------- anime-offline-database ----------

#[derive(Debug, Deserialize)]
pub struct Anime {
    pub sources: Vec<String>,
    pub title: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub episodes: i32,
    pub status: String,
    #[serde(rename = "animeSeason")]
    pub season: AnimeSeason,
    pub picture: Option<String>,
    pub thumbnail: Option<String>,
    pub duration: Option<AnimeDuration>,
    pub score: Option<AnimeScore>,
    #[serde(default)]
    pub synonyms: Vec<String>,
    #[serde(default)]
    pub studios: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Deserialize)]
pub struct AnimeSeason {
    pub season: String,
    pub year: Option<i32>,
}

#[derive(Debug, Deserialize)]
pub struct AnimeDuration {
    pub value: i64,
    pub unit: String,
}

#[derive(Debug, Deserialize)]
pub struct AnimeScore {
    #[serde(rename = "arithmeticMean")]
    pub mean: f64,
}

impl Anime {
    pub fn mal_id(&self) -> Option<i64> {
        self.sources
            .iter()
            .find_map(|source| source.strip_prefix("https://myanimelist.net/anime/")?.parse().ok())
    }
}

/// Downloads the newest release once (about 60 MB of JSON lines) and parses the anime in it.
/// Offline, the newest release already on disk is used instead.
pub async fn offline_database(dir: &Path, offline: bool) -> laravel::Result<(String, Vec<Anime>)> {
    let latest = if offline {
        Err(laravel::Error::msg(
            "No release of the anime-offline-database is saved yet.",
        ))
    } else {
        latest_release(dir).await
    };
    let (tag, path) = match latest {
        Ok(found) => found,
        Err(error) => newest_cached(dir).ok_or(error)?,
    };

    let text = tokio::fs::read_to_string(&path).await?;
    let anime = text
        .lines()
        .skip(1)
        .filter_map(|line| serde_json::from_str::<Anime>(line).ok())
        .collect();

    Ok((tag, anime))
}

async fn latest_release(dir: &Path) -> laravel::Result<(String, PathBuf)> {
    let release: Value = client::get(DATABASE_RELEASE)
        .header("user-agent", user_agent())
        .accept_json()
        .ensure_successful()
        .await?
        .json()?;
    let tag = release["tag_name"].as_str().unwrap_or("unknown").to_owned();
    let path = dir.join(format!("{DATABASE_CACHE}{tag}.jsonl"));
    if path.exists() {
        return Ok((tag, path));
    }

    let url = release["assets"]
        .as_array()
        .and_then(|assets| {
            assets
                .iter()
                .find(|asset| asset["name"] == "anime-offline-database.jsonl")
        })
        .and_then(|asset| asset["browser_download_url"].as_str())
        .ok_or_else(|| laravel::Error::msg("The release has no anime-offline-database.jsonl asset."))?;

    let partial = path.with_extension("part");
    let mut file = tokio::fs::File::create(&partial).await?;
    let mut chunks = client::get(url)
        .header("user-agent", user_agent())
        .timeout(60.seconds())
        .ensure_successful()
        .stream()
        .await?
        .chunks();
    while let Some(chunk) = chunks.try_next().await? {
        file.write_all(&chunk).await?;
    }
    file.flush().await?;
    tokio::fs::rename(&partial, &path).await?;

    Ok((tag, path))
}

fn newest_cached(dir: &Path) -> Option<(String, PathBuf)> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(DATABASE_CACHE) && name.ends_with(".jsonl"))
        })
        .collect();
    found.sort();
    let path = found.pop()?;
    let tag = path
        .file_stem()?
        .to_str()?
        .trim_start_matches(DATABASE_CACHE)
        .to_owned();

    Some((tag, path))
}

// ---------- Wikidata ----------

/// One anime item on Wikidata, keyed by its MyAnimeList id.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AnimeItem {
    pub item: String,
    pub links: f64,
    pub parent_links: f64,
    pub english: Option<String>,
    pub japanese: Option<String>,
    pub article: Option<String>,
    pub parent_article: Option<String>,
}

const ANIME_QUERY: &str = r#"
SELECT ?item ?mal ?links ?en ?ja ?article (MAX(?plinks) AS ?parent) (SAMPLE(?particle) AS ?parentArticle) WHERE {
  ?item wdt:P4086 ?mal ; wikibase:sitelinks ?links .
  OPTIONAL { ?item rdfs:label ?en FILTER(lang(?en) = "en") }
  OPTIONAL { ?item rdfs:label ?ja FILTER(lang(?ja) = "ja") }
  OPTIONAL { ?article schema:about ?item ; schema:isPartOf <https://en.wikipedia.org/> }
  OPTIONAL {
    ?item wdt:P144|wdt:P179 ?p .
    ?p wikibase:sitelinks ?plinks .
    OPTIONAL { ?particle schema:about ?p ; schema:isPartOf <https://en.wikipedia.org/> }
  }
} GROUP BY ?item ?mal ?links ?en ?ja ?article
"#;

/// Every anime on Wikidata that has a MyAnimeList id: about 7,500 items in one query.
pub async fn anime_items(dir: &Path, offline: bool) -> laravel::Result<HashMap<i64, AnimeItem>> {
    cached(dir, "wikidata-anime.json", offline, || async {
        let rows = sparql(ANIME_QUERY).await?;
        let mut items: HashMap<i64, AnimeItem> = HashMap::new();

        for row in rows {
            let Some(mal) = binding(&row, "mal").and_then(|mal| mal.parse::<i64>().ok()) else {
                continue;
            };
            let candidate = AnimeItem {
                item: entity(binding(&row, "item").unwrap_or_default()),
                links: number(&row, "links"),
                parent_links: number(&row, "parent"),
                english: binding(&row, "en"),
                japanese: binding(&row, "ja"),
                article: binding(&row, "article").as_deref().and_then(article_title),
                parent_article: binding(&row, "parentArticle").as_deref().and_then(article_title),
            };
            let better = items
                .get(&mal)
                .is_none_or(|current| candidate.links + candidate.parent_links > current.links + current.parent_links);
            if better {
                items.insert(mal, candidate);
            }
        }

        Ok(items)
    })
    .await
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CharacterItem {
    pub item: String,
    pub links: f64,
    pub name: String,
    pub native: Option<String>,
    pub summary: Option<String>,
    pub gender: Option<String>,
    pub kinds: Vec<String>,
    pub affiliation: Option<String>,
    pub voices: Vec<String>,
    pub article: Option<String>,
    /// Month and day, when Wikidata records one.
    #[serde(default)]
    pub birthday: Option<(u8, u8)>,
}

/// The works each anime is based on or part of, two hops at most (a TV season finds its manga),
/// because characters and settings are usually recorded on the manga or the franchise.
pub async fn works(dir: &Path, anime: &[String], offline: bool) -> laravel::Result<HashMap<String, Vec<String>>> {
    let mut works: HashMap<String, Vec<String>> =
        cached(dir, "wikidata-works.json", offline, || async { Ok(HashMap::new()) }).await?;
    let missing: Vec<&String> = anime
        .iter()
        .filter(|item| !offline && !works.contains_key(*item))
        .collect();
    for batch in missing.chunks(150) {
        let query = WORKS_QUERY.replace("{VALUES}", &values(batch.iter().map(|item| item.as_str())));
        for item in batch {
            works.entry((*item).clone()).or_insert_with(|| vec![(*item).clone()]);
        }
        for row in sparql(&query).await? {
            let item = entity(binding(&row, "anime").unwrap_or_default());
            let found = works.entry(item).or_default();
            for hop in ["w1", "w2"] {
                if let Some(work) = binding(&row, hop).map(entity)
                    && !found.contains(&work)
                {
                    found.push(work);
                }
            }
        }
        save(dir, "wikidata-works.json", &works)?;
    }
    Ok(works)
}

/// The best-known `cast` characters for each anime item, in three cached steps:
///
/// 1. every character recorded as appearing in the anime's works (real people left out);
/// 2. the cast for each anime: characters with an English Wikipedia article first, then by how
///    many Wikipedias cover them;
/// 3. the details of only the characters kept.
///
/// Asking in this order keeps every Wikidata query small: the one-shot version timed out.
pub async fn characters(
    dir: &Path,
    anime: &[String],
    works: &HashMap<String, Vec<String>>,
    cast: usize,
    offline: bool,
) -> laravel::Result<HashMap<String, Vec<CharacterItem>>> {
    let mut appearances: HashMap<String, Vec<(String, f64, bool)>> =
        cached(dir, "wikidata-appearances.json", offline, || async {
            Ok(HashMap::new())
        })
        .await?;
    let mut all_works: Vec<String> = anime
        .iter()
        .filter_map(|item| works.get(item))
        .flatten()
        .cloned()
        .collect();
    all_works.sort();
    all_works.dedup();
    let missing: Vec<&String> = all_works
        .iter()
        .filter(|work| !offline && !appearances.contains_key(*work))
        .collect();
    for batch in missing.chunks(40) {
        let query = APPEARANCES_QUERY.replace("{VALUES}", &values(batch.iter().map(|work| work.as_str())));
        for work in batch {
            appearances.entry((*work).clone()).or_default();
        }
        for row in sparql(&query).await? {
            let work = entity(binding(&row, "work").unwrap_or_default());
            let character = entity(binding(&row, "char").unwrap_or_default());
            let list = appearances.entry(work).or_default();
            if !list.iter().any(|(known, _, _)| known == &character) {
                list.push((character, number(&row, "links"), binding(&row, "article").is_some()));
            }
        }
        save(dir, "wikidata-appearances.json", &appearances)?;
    }

    let mut casts: HashMap<String, Vec<String>> = HashMap::new();
    for item in anime {
        let mut people: Vec<&(String, f64, bool)> = works
            .get(item)
            .into_iter()
            .flatten()
            .filter_map(|work| appearances.get(work))
            .flatten()
            .collect();
        people.sort_by(|a, b| b.2.cmp(&a.2).then(b.1.total_cmp(&a.1)).then(a.0.cmp(&b.0)));
        people.dedup_by(|a, b| a.0 == b.0);
        casts.insert(
            item.clone(),
            people.into_iter().take(cast).map(|(id, _, _)| id.clone()).collect(),
        );
    }

    let mut people: HashMap<String, CharacterItem> =
        cached(dir, "wikidata-people.json", offline, || async { Ok(HashMap::new()) }).await?;
    let mut wanted: Vec<&String> = casts
        .values()
        .flatten()
        .filter(|id| !offline && !people.contains_key(*id))
        .collect();
    wanted.sort();
    wanted.dedup();
    for batch in wanted.chunks(80) {
        let query = PEOPLE_QUERY.replace("{VALUES}", &values(batch.iter().map(|id| id.as_str())));
        for row in sparql(&query).await? {
            let Some(name) = binding(&row, "en") else {
                continue;
            };
            let character = CharacterItem {
                item: entity(binding(&row, "char").unwrap_or_default()),
                links: number(&row, "links"),
                name,
                native: binding(&row, "ja"),
                summary: binding(&row, "desc"),
                gender: binding(&row, "gender"),
                kinds: split(binding(&row, "kinds")),
                affiliation: binding(&row, "group"),
                voices: split(binding(&row, "voices")),
                article: binding(&row, "article").as_deref().and_then(article_title),
                birthday: binding(&row, "born")
                    .as_deref()
                    .and_then(date_birthday)
                    .or_else(|| binding(&row, "bday").as_deref().and_then(named_birthday)),
            };
            people.insert(character.item.clone(), character);
        }
        save(dir, "wikidata-people.json", &people)?;
    }

    Ok(casts
        .into_iter()
        .map(|(item, ids)| {
            let cast = ids.iter().filter_map(|id| people.get(id).cloned()).collect();
            (item, cast)
        })
        .collect())
}

/// A real place a story is set in, with its coordinates.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Place {
    pub item: String,
    pub name: String,
    pub native: Option<String>,
    pub latitude: f64,
    pub longitude: f64,
}

/// The real places each work is set in ("narrative location", P840), for the works of every
/// anime. Countries, continents, oceans and seas are left out: "Japan" is not somewhere a fan
/// can go and stand.
pub async fn places(
    dir: &Path,
    works: &HashMap<String, Vec<String>>,
    offline: bool,
) -> laravel::Result<HashMap<String, Vec<Place>>> {
    let mut places: HashMap<String, Vec<Place>> =
        cached(dir, "wikidata-places.json", offline, || async { Ok(HashMap::new()) }).await?;
    let mut all_works: Vec<&String> = works
        .values()
        .flatten()
        .filter(|work| !offline && !places.contains_key(*work))
        .collect();
    all_works.sort();
    all_works.dedup();
    for batch in all_works.chunks(150) {
        let query = PLACES_QUERY.replace("{VALUES}", &values(batch.iter().map(|work| work.as_str())));
        for work in batch {
            places.entry((*work).clone()).or_default();
        }
        for row in sparql(&query).await? {
            let work = entity(binding(&row, "work").unwrap_or_default());
            let (Some(name), Some((longitude, latitude))) =
                (binding(&row, "en"), binding(&row, "coord").as_deref().and_then(point))
            else {
                continue;
            };
            let item = entity(binding(&row, "place").unwrap_or_default());
            let list = places.entry(work).or_default();
            if !list.iter().any(|known| known.item == item) {
                list.push(Place {
                    item,
                    name,
                    native: binding(&row, "ja"),
                    latitude,
                    longitude,
                });
            }
        }
        save(dir, "wikidata-places.json", &places)?;
    }
    Ok(places)
}

const PLACES_QUERY: &str = r#"
SELECT ?work ?place ?en ?ja (SAMPLE(?c) AS ?coord) WHERE {
  VALUES ?work { {VALUES} }
  ?work wdt:P840 ?place .
  ?place wdt:P625 ?c ; rdfs:label ?en FILTER(lang(?en) = "en")
  OPTIONAL { ?place rdfs:label ?ja FILTER(lang(?ja) = "ja") }
  FILTER NOT EXISTS {
    VALUES ?broad { wd:Q6256 wd:Q3624078 wd:Q5107 wd:Q9430 wd:Q165 wd:Q1620908 wd:Q82794 wd:Q7275 }
    ?place wdt:P31 ?broad
  }
} GROUP BY ?work ?place ?en ?ja
"#;

/// "Point(139.69 35.68)" as (longitude, latitude).
fn point(wkt: &str) -> Option<(f64, f64)> {
    let inner = wkt.strip_prefix("Point(")?.strip_suffix(')')?;
    let (longitude, latitude) = inner.split_once(' ')?;
    Some((longitude.parse().ok()?, latitude.parse().ok()?))
}

/// The month and day of a full date of birth ("1989-12-07T00:00:00Z").
fn date_birthday(date: &str) -> Option<(u8, u8)> {
    let date = date.trim_start_matches('-');
    let mut parts = date.split('-').skip(1);
    let month: u8 = parts.next()?.parse().ok()?;
    let day: u8 = parts.next()?.get(..2)?.parse().ok()?;
    valid_birthday(month, day)
}

/// A birthday item's English label ("October 11"). Other calendars are left out.
fn named_birthday(label: &str) -> Option<(u8, u8)> {
    const MONTHS: [&str; 12] = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let (month, day) = label.split_once(' ')?;
    let month = MONTHS.iter().position(|name| *name == month)? as u8 + 1;
    valid_birthday(month, day.parse().ok()?)
}

fn valid_birthday(month: u8, day: u8) -> Option<(u8, u8)> {
    let days = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    (1..=12).contains(&month).then_some(())?;
    (1..=days[usize::from(month - 1)])
        .contains(&day)
        .then_some((month, day))
}

fn values<'a>(ids: impl Iterator<Item = &'a str>) -> String {
    ids.map(|id| format!("wd:{id}")).collect::<Vec<_>>().join(" ")
}

const WORKS_QUERY: &str = r#"
SELECT ?anime ?w1 ?w2 WHERE {
  VALUES ?anime { {VALUES} }
  OPTIONAL { ?anime wdt:P144|wdt:P179|wdt:P8345 ?w1 . OPTIONAL { ?w1 wdt:P144|wdt:P179|wdt:P8345 ?w2 } }
}
"#;

const APPEARANCES_QUERY: &str = r#"
SELECT ?work ?char ?links ?article WHERE {
  VALUES ?work { {VALUES} }
  ?char wdt:P1441 ?work ; wikibase:sitelinks ?links .
  FILTER NOT EXISTS { ?char wdt:P31 wd:Q5 }
  OPTIONAL { ?article schema:about ?char ; schema:isPartOf <https://en.wikipedia.org/> }
}
"#;

const PEOPLE_QUERY: &str = r#"
SELECT ?char ?links ?en ?ja ?desc ?article
       (SAMPLE(?genderLabel) AS ?gender) (SAMPLE(?groupLabel) AS ?group)
       (GROUP_CONCAT(DISTINCT ?kindLabel; separator="|") AS ?kinds)
       (GROUP_CONCAT(DISTINCT ?vaLabel; separator="|") AS ?voices)
       (SAMPLE(?dob) AS ?born) (SAMPLE(?bdLabel) AS ?bday)
WHERE {
  VALUES ?char { {VALUES} }
  ?char wikibase:sitelinks ?links ; rdfs:label ?en FILTER(lang(?en) = "en")
  OPTIONAL { ?char rdfs:label ?ja FILTER(lang(?ja) = "ja") }
  OPTIONAL { ?char schema:description ?desc FILTER(lang(?desc) = "en") }
  OPTIONAL { ?char wdt:P21 ?g . ?g rdfs:label ?genderLabel FILTER(lang(?genderLabel) = "en") }
  OPTIONAL { ?char wdt:P31 ?k . ?k rdfs:label ?kindLabel FILTER(lang(?kindLabel) = "en") }
  OPTIONAL { ?char wdt:P463 ?m . ?m rdfs:label ?groupLabel FILTER(lang(?groupLabel) = "en") }
  OPTIONAL { ?char wdt:P725 ?va . ?va rdfs:label ?vaLabel FILTER(lang(?vaLabel) = "en") }
  OPTIONAL { ?char p:P569/psv:P569 [ wikibase:timeValue ?dob ; wikibase:timePrecision 11 ] }
  OPTIONAL { ?char wdt:P3150 ?bd . ?bd rdfs:label ?bdLabel FILTER(lang(?bdLabel) = "en") }
  OPTIONAL { ?article schema:about ?char ; schema:isPartOf <https://en.wikipedia.org/> }
} GROUP BY ?char ?links ?en ?ja ?desc ?article
"#;

async fn sparql(query: &str) -> laravel::Result<Vec<Value>> {
    let response: Value = client::get(SPARQL)
        .query([("query", query)])
        .header("user-agent", user_agent())
        .accept("application/sparql-results+json")
        .timeout(90.seconds())
        .retry(6, Backoff::exponential(10.seconds()))
        .total_timeout(600.seconds())
        .ensure_successful()
        .await?
        .json()?;

    // The query service allows a minute of query time per minute per client; a short pause
    // between batches keeps a long import inside that without tripping 429s.
    tokio::time::sleep(std::time::Duration::from_secs(1)).await;

    Ok(response["results"]["bindings"].as_array().cloned().unwrap_or_default())
}

fn binding(row: &Value, name: &str) -> Option<String> {
    row[name]["value"]
        .as_str()
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
}

fn number(row: &Value, name: &str) -> f64 {
    binding(row, name).and_then(|value| value.parse().ok()).unwrap_or(0.0)
}

fn entity(uri: String) -> String {
    uri.trim_start_matches("http://www.wikidata.org/entity/").to_owned()
}

fn split(value: Option<String>) -> Vec<String> {
    value
        .map(|value| {
            value
                .split('|')
                .filter(|part| !part.is_empty())
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default()
}

fn article_title(url: &str) -> Option<String> {
    url.strip_prefix("https://en.wikipedia.org/wiki/").map(str::to_owned)
}

// ---------- Wikipedia ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Summary {
    pub extract: String,
    pub url: String,
    pub image: Option<String>,
}

/// The lead paragraph of each article (already URL-encoded titles), four requests at a time.
/// Missing and disambiguation pages are remembered as `None` so they aren't asked for again.
pub async fn summaries(
    dir: &Path,
    titles: Vec<String>,
    offline: bool,
) -> laravel::Result<HashMap<String, Option<Summary>>> {
    let mut all: HashMap<String, Option<Summary>> = cached(dir, "wikipedia-summaries.json", offline, || async {
        Ok(HashMap::new())
    })
    .await?;
    let mut missing: Vec<String> = titles
        .into_iter()
        .filter(|title| !offline && !all.contains_key(title))
        .collect();
    missing.sort();
    missing.dedup();

    for batch in missing.chunks(200) {
        let fetched: Vec<(String, laravel::Result<Option<Summary>>)> = stream::iter(batch.iter().cloned())
            .map(|title| async move {
                let summary = summary(&title).await;
                (title, summary)
            })
            .buffered(2)
            .collect()
            .await;
        // A failed request (rate limited, timed out) is left out, so the next run asks again;
        // only a real answer, an article or the lack of one, is remembered.
        all.extend(
            fetched
                .into_iter()
                .filter_map(|(title, summary)| Some((title, summary.ok()?))),
        );
        save(dir, "wikipedia-summaries.json", &all)?;
    }

    Ok(all)
}

/// The article's summary, `Ok(None)` when Wikipedia has no such article, and an error when the
/// request failed and should be tried again on a later run.
async fn summary(title: &str) -> laravel::Result<Option<Summary>> {
    let request = client::get(format!("{SUMMARY}{title}"))
        .header("user-agent", user_agent())
        .accept_json()
        .retry(4, Backoff::exponential(1.seconds()))
        .retry_when(|error, _attempt| !matches!(error, client::Error::Status(response) if response.status() == 404));
    let response = match request.await {
        Ok(response) => response,
        Err(client::Error::Status(response)) if response.status() == 404 => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let page: Value = response.json()?;
    if page["type"] != "standard" {
        return Ok(None);
    }
    let extract = page["extract"].as_str().unwrap_or_default().trim().to_owned();
    if extract.is_empty() {
        return Ok(None);
    }

    Ok(Some(Summary {
        extract,
        url: page["content_urls"]["desktop"]["page"]
            .as_str()
            .map_or_else(|| format!("https://en.wikipedia.org/wiki/{title}"), str::to_owned),
        image: page["thumbnail"]["source"].as_str().map(str::to_owned),
    }))
}

// ---------- Poster colours ----------

/// Each poster's theme colour, from its small thumbnail. The image is read once and dropped.
pub async fn colours(
    dir: &Path,
    thumbnails: Vec<(i64, String)>,
    offline: bool,
) -> laravel::Result<HashMap<i64, Option<String>>> {
    let mut all: HashMap<i64, Option<String>> =
        cached(dir, "colours.json", offline, || async { Ok(HashMap::new()) }).await?;
    let missing: Vec<(i64, String)> = thumbnails
        .into_iter()
        .filter(|(id, _)| !offline && !all.contains_key(id))
        .collect();

    for batch in missing.chunks(200) {
        let fetched: Vec<(i64, Option<String>)> = stream::iter(batch.iter().cloned())
            .map(|(id, url)| async move {
                let colour = match client::get(&url).header("user-agent", user_agent()).await {
                    Ok(response) if response.successful() => super::colour::from_image(response.bytes()),
                    _ => None,
                };
                (id, colour)
            })
            .buffered(4)
            .collect()
            .await;
        all.extend(fetched);
        save(dir, "colours.json", &all)?;
    }

    Ok(all)
}

// ---------- Cache ----------

/// A saved answer, or a fresh one that is then saved. Offline, a missing file is an error: the
/// first run has to fetch.
async fn cached<T, F, Fut>(dir: &Path, name: &str, offline: bool, fetch: F) -> laravel::Result<T>
where
    T: Serialize + DeserializeOwned,
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = laravel::Result<T>>,
{
    let path = dir.join(name);
    if let Ok(bytes) = std::fs::read(&path)
        && let Ok(value) = serde_json::from_slice(&bytes)
    {
        return Ok(value);
    }
    if offline {
        return Err(laravel::Error::msg(format!(
            "{} isn't saved yet: run `koma:catalogue` once without --offline.",
            path.display()
        )));
    }

    let value = fetch().await?;
    save(dir, name, &value)?;
    Ok(value)
}

fn save<T: Serialize>(dir: &Path, name: &str, value: &T) -> laravel::Result<()> {
    std::fs::write(dir.join(name), serde_json::to_vec(value)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn birthdays_come_from_full_dates_or_named_days() {
        assert_eq!(date_birthday("1989-12-07T00:00:00Z"), Some((12, 7)));
        assert_eq!(date_birthday("-0188-02-29T00:00:00Z"), Some((2, 29)));
        assert_eq!(named_birthday("October 11"), Some((10, 11)));
        assert_eq!(named_birthday("3rd day of the 3rd month in the Chinese calendar"), None);
        assert_eq!(named_birthday("February 30"), None);
    }

    #[test]
    fn coordinates_read_longitude_first() {
        assert_eq!(point("Point(139.5 35.25)"), Some((139.5, 35.25)));
        assert_eq!(point("nonsense"), None);
    }
}
