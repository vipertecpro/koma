//! Builds `storage/catalogue/catalogue.json`: picks the best-documented series, joins the three
//! sources and shapes each record the way the seeder loads it.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use super::sources::{self, Anime, AnimeItem, CharacterItem, Place, Summary};
use super::{Catalogue, CharacterRecord, DIR, FILE, PlaceRecord, SeriesRecord};

/// What one run did, for the command to report.
pub struct Report {
    pub release: String,
    pub series: usize,
    pub characters: usize,
    pub with_synopsis: usize,
    pub with_colour: usize,
    pub with_birthday: usize,
    pub with_places: usize,
}

pub async fn run(count: usize, cast: usize, offline: bool, mut progress: impl FnMut(&str)) -> laravel::Result<Report> {
    let dir = Path::new(DIR);
    std::fs::create_dir_all(dir)?;

    progress("Reading the anime-offline-database...");
    let (release, anime) = sources::offline_database(dir, offline).await?;
    progress("Asking Wikidata which anime are best documented...");
    let items = sources::anime_items(dir, offline).await?;

    let chosen = choose(anime, &items, count);
    progress(&format!(
        "Chose {} series. Fetching their casts from Wikidata...",
        chosen.len()
    ));
    let item_ids: Vec<String> = unique(chosen.iter().map(|(_, item)| item.item.clone()));
    let works = sources::works(dir, &item_ids, offline).await?;
    let casts = sources::characters(dir, &item_ids, &works, cast, offline).await?;
    progress("Finding the real places the stories are set in...");
    let settings = sources::places(dir, &works, offline).await?;
    let places: HashMap<String, Vec<Place>> = item_ids
        .iter()
        .map(|item| {
            let mut found: Vec<Place> = Vec::new();
            for place in works
                .get(item)
                .into_iter()
                .flatten()
                .filter_map(|work| settings.get(work))
                .flatten()
            {
                if !found.iter().any(|known| known.item == place.item) {
                    found.push(place.clone());
                }
            }
            found.truncate(12);
            (item.clone(), found)
        })
        .collect();

    let casts: HashMap<String, Vec<CharacterItem>> = casts
        .into_iter()
        .map(|(anime, mut people)| {
            people.sort_by(|a, b| {
                b.article
                    .is_some()
                    .cmp(&a.article.is_some())
                    .then(b.links.total_cmp(&a.links))
            });
            people.truncate(cast);
            (anime, people)
        })
        .collect();

    progress("Fetching synopses and biographies from Wikipedia...");
    let mut titles: Vec<String> = chosen
        .iter()
        .filter_map(|(_, item)| item.article.clone().or_else(|| item.parent_article.clone()))
        .collect();
    titles.extend(casts.values().flatten().filter_map(|person| person.article.clone()));
    let summaries = sources::summaries(dir, titles, offline).await?;

    progress("Picking each poster's theme colour...");
    let thumbnails = chosen
        .iter()
        .filter_map(|(anime, _)| Some((anime.mal_id()?, poster(anime.thumbnail.as_deref())?)))
        .collect();
    let colours = sources::colours(dir, thumbnails, offline).await?;

    let mut characters: Vec<CharacterRecord> = Vec::new();
    let mut known: HashSet<String> = HashSet::new();
    let series: Vec<SeriesRecord> = chosen
        .iter()
        .map(|(anime, item)| {
            let cast = casts.get(&item.item).cloned().unwrap_or_default();
            for person in &cast {
                if known.insert(person.item.clone()) {
                    characters.push(character(person, &summaries));
                }
            }
            let mut record = series(anime, item, &cast, &summaries, &colours);
            record.places = places
                .get(&item.item)
                .into_iter()
                .flatten()
                .map(|place| PlaceRecord {
                    wikidata_id: place.item.clone(),
                    name: place.name.clone(),
                    name_native: place.native.clone().filter(|native| native != &place.name),
                    latitude: place.latitude,
                    longitude: place.longitude,
                })
                .collect();
            record
        })
        .collect();

    let report = Report {
        release: release.clone(),
        series: series.len(),
        characters: characters.len(),
        with_synopsis: series.iter().filter(|record| record.synopsis.is_some()).count(),
        with_colour: series.iter().filter(|record| record.theme_colour.is_some()).count(),
        with_birthday: characters.iter().filter(|record| record.birthday.is_some()).count(),
        with_places: series.iter().filter(|record| !record.places.is_empty()).count(),
    };
    let catalogue = Catalogue {
        release,
        series,
        characters,
    };
    std::fs::write(FILE, serde_json::to_vec(&catalogue)?)?;

    Ok(report)
}

/// The `count` best-documented anime: how many Wikipedias cover the series, plus a share of the
/// franchise it belongs to (capped, so a famous source novel can't carry an obscure adaptation),
/// plus the cross-site score. Specials, music videos and adult titles are left out.
fn choose(anime: Vec<Anime>, items: &HashMap<i64, AnimeItem>, count: usize) -> Vec<(Anime, &AnimeItem)> {
    let mut ranked: Vec<(f64, Anime, &AnimeItem)> = anime
        .into_iter()
        .filter(|anime| matches!(anime.kind.as_str(), "TV" | "MOVIE" | "ONA" | "OVA"))
        .filter(|anime| !anime.tags.iter().any(|tag| tag == "hentai" || tag == "erotica"))
        .filter_map(|anime| {
            let item = items.get(&anime.mal_id()?)?;
            let score = anime.score.as_ref().map_or(0.0, |score| score.mean);
            let rank = item.links + 0.6 * item.parent_links.min(80.0) + 1.5 * score;
            Some((rank, anime, item))
        })
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.title.cmp(&b.1.title)));

    ranked
        .into_iter()
        .take(count)
        .map(|(_, anime, item)| (anime, item))
        .collect()
}

fn series(
    anime: &Anime,
    item: &AnimeItem,
    cast: &[CharacterItem],
    summaries: &HashMap<String, Option<Summary>>,
    colours: &HashMap<i64, Option<String>>,
) -> SeriesRecord {
    let mal_id = anime.mal_id().unwrap_or_default();
    let summary = item
        .article
        .as_ref()
        .or(item.parent_article.as_ref())
        .and_then(|title| summaries.get(title).cloned().flatten());

    let country = country(&anime.tags);

    SeriesRecord {
        mal_id,
        wikidata_id: Some(item.item.clone()),
        title: english_title(item.english.as_deref(), &anime.title),
        title_romaji: anime.title.clone(),
        // In the language the series was made in, or none: a Japanese release title on a donghua
        // or aeni would read as its original.
        title_native: match country {
            "CN" => chinese_title(&anime.synonyms),
            "KR" => korean_title(&anime.synonyms),
            _ => native_title(&anime.synonyms, item.japanese.as_deref()),
        },
        country: country.to_owned(),
        synopsis: summary.as_ref().map(|summary| summary.extract.clone()),
        synopsis_url: summary.map(|summary| summary.url),
        format: match anime.kind.as_str() {
            "MOVIE" => "movie",
            "OVA" => "ova",
            "ONA" => "ona",
            _ => "tv",
        }
        .to_owned(),
        status: match anime.status.as_str() {
            "ONGOING" => "airing",
            "UPCOMING" => "upcoming",
            _ => "finished",
        }
        .to_owned(),
        season: match anime.season.season.as_str() {
            "UNDEFINED" => None,
            season => Some(season.to_lowercase()),
        },
        year: anime.season.year,
        episodes: anime.episodes.max(if anime.status == "UPCOMING" { 0 } else { 1 }),
        duration_minutes: anime
            .duration
            .as_ref()
            .map_or(24, |duration| match duration.unit.as_str() {
                "SECONDS" => (duration.value / 60).max(1) as i32,
                _ => duration.value as i32,
            }),
        studio: anime.studios.first().map(|studio| studio_name(studio)),
        genres: genres(&anime.tags),
        tags: anime.tags.iter().take(12).cloned().collect(),
        score: anime.score.as_ref().map(|score| (score.mean * 100.0).round() / 100.0),
        cover_url: poster(anime.picture.as_deref()),
        theme_colour: colours.get(&mal_id).cloned().flatten(),
        characters: cast.iter().map(|person| person.item.clone()).collect(),
        places: Vec::new(),
    }
}

fn character(person: &CharacterItem, summaries: &HashMap<String, Option<Summary>>) -> CharacterRecord {
    let biography = person
        .article
        .as_ref()
        .and_then(|title| summaries.get(title).cloned().flatten());
    // Only the article's lead image: it is the character's own art. The Commons image on a
    // character's Wikidata item is usually a cosplay photo, which would show a real person as
    // the character; those characters get the typographic portrait instead.
    let image_url = biography.as_ref().and_then(|summary| summary.image.clone());

    CharacterRecord {
        wikidata_id: person.item.clone(),
        name: person.name.clone(),
        name_native: person.native.clone().filter(|native| native != &person.name),
        summary: person.summary.clone(),
        biography: biography.as_ref().map(|summary| summary.extract.clone()),
        biography_url: biography.map(|summary| summary.url),
        gender: person.gender.as_deref().map(capitalise),
        kind: kind(&person.kinds),
        affiliation: person.affiliation.clone(),
        voices: person.voices.iter().take(4).cloned().collect(),
        image_url,
        birthday: person.birthday,
    }
}

/// Wikidata's English label, without the ", season 1" it gives first seasons. A label that is
/// only the romaji again, or missing, falls back to the romaji title.
fn english_title(english: Option<&str>, romaji: &str) -> String {
    let Some(english) = english.map(str::trim).filter(|english| !english.is_empty()) else {
        return romaji.to_owned();
    };
    match english.rsplit_once(", season ") {
        Some((base, "1")) => base.to_owned(),
        Some((base, number)) if number.chars().all(|c| c.is_ascii_digit()) => format!("{base} Season {number}"),
        _ => english.to_owned(),
    }
}

/// The Japanese title: a synonym written in kana and kanji (Chinese titles have no kana), or
/// Wikidata's Japanese label without its disambiguating brackets.
fn native_title(synonyms: &[String], japanese: Option<&str>) -> Option<String> {
    let has_kana = |text: &str| text.chars().any(|c| matches!(c, '\u{3040}'..='\u{30ff}'));
    let all_japanese = |text: &str| {
        text.chars().all(|c| {
            matches!(c, '\u{3000}'..='\u{30ff}' | '\u{4e00}'..='\u{9fff}' | '\u{ff00}'..='\u{ffef}' | ' ' | '!' | '?' | '0'..='9')
        })
    };

    synonyms
        .iter()
        .find(|synonym| has_kana(synonym) && all_japanese(synonym))
        .cloned()
        .or_else(|| {
            let label = japanese?.split(['(', '（']).next()?.trim().to_owned();
            (!label.is_empty()).then_some(label)
        })
}

/// Where a series was made, from the database's tags. Read from the full list: the record keeps
/// only the first twelve tags, and in about a third of cases the country tag comes later.
fn country(tags: &[String]) -> &'static str {
    let tagged = |names: &[&str]| tags.iter().any(|tag| names.contains(&tag.as_str()));
    if tagged(&["chinese animation", "chinese production"]) {
        "CN"
    } else if tagged(&["korean animation", "south korean production"]) {
        "KR"
    } else {
        "JP"
    }
}

/// A donghua's own title: a synonym written only in Han characters.
fn chinese_title(synonyms: &[String]) -> Option<String> {
    synonyms
        .iter()
        .find(|synonym| {
            synonym.chars().any(|c| matches!(c, '\u{4e00}'..='\u{9fff}'))
                && synonym
                    .chars()
                    .all(|c| matches!(c, '\u{4e00}'..='\u{9fff}' | '\u{3000}'..='\u{303f}' | '\u{ff00}'..='\u{ffef}' | ' ' | '0'..='9'))
        })
        .cloned()
}

/// An aeni's own title: a synonym in Hangul, with no kana.
fn korean_title(synonyms: &[String]) -> Option<String> {
    synonyms
        .iter()
        .find(|synonym| {
            synonym.chars().any(|c| matches!(c, '\u{ac00}'..='\u{d7a3}'))
                && !synonym.chars().any(|c| matches!(c, '\u{3040}'..='\u{30ff}'))
        })
        .cloned()
}

/// The database lower-cases studios ("wit studio, inc."); this restores readable names.
fn studio_name(studio: &str) -> String {
    let trimmed = studio
        .trim_end_matches(" co., ltd.")
        .trim_end_matches(", inc.")
        .trim_end_matches(" inc.")
        .trim_end_matches(" ltd.");
    trimmed
        .split(' ')
        .map(|word| match word {
            "a-1" => "A-1".to_owned(),
            "j.c.staff" => "J.C.Staff".to_owned(),
            "ufotable" => word.to_owned(),
            "mappa" | "olm" | "cgi" | "tms" | "pa" => word.to_uppercase(),
            _ if word.contains('.') && word.len() <= 4 => word.to_uppercase(),
            _ => capitalise(word),
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Koma's genre names, picked from the database's tags in a fixed order so the main genre comes first.
fn genres(tags: &[String]) -> Vec<String> {
    const MAP: &[(&str, &str)] = &[
        ("shounen", "Shonen"),
        ("shoujo", "Shojo"),
        ("seinen", "Seinen"),
        ("josei", "Josei"),
        ("isekai", "Isekai"),
        ("mecha", "Mecha"),
        ("action", "Action"),
        ("adventure", "Adventure"),
        ("fantasy", "Fantasy"),
        ("science fiction", "Sci-fi"),
        ("sci-fi", "Sci-fi"),
        ("romance", "Romance"),
        ("comedy", "Comedy"),
        ("drama", "Drama"),
        ("slice of life", "Slice of life"),
        ("sports", "Sports"),
        ("mystery", "Mystery"),
        ("horror", "Horror"),
        ("psychological", "Psychological"),
        ("supernatural", "Supernatural"),
        ("music", "Music and idols"),
        ("idols", "Music and idols"),
    ];
    let mut out: Vec<String> = Vec::new();
    for (tag, genre) in MAP {
        if tags.iter().any(|known| known == tag) && !out.iter().any(|seen| seen == genre) {
            out.push((*genre).to_owned());
        }
    }
    out.truncate(4);
    out
}

/// The most specific kind: "fictional human" over "anime character", shown as "Human".
fn kind(kinds: &[String]) -> Option<String> {
    let specific = kinds
        .iter()
        .find(|kind| !kind.contains("character"))
        .or_else(|| kinds.first())?;
    let cleaned = specific
        .trim_start_matches("fictional ")
        .trim_end_matches(" in a work of fiction")
        .trim();

    Some(capitalise(cleaned))
}

/// The database's placeholder for a missing poster is a picture of nothing; treat it as no poster.
fn poster(url: Option<&str>) -> Option<String> {
    url.filter(|url| !url.contains("no_pic")).map(str::to_owned)
}

fn capitalise(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

fn unique(values: impl Iterator<Item = String>) -> Vec<String> {
    let mut seen = HashSet::new();
    values.filter(|value| seen.insert(value.clone())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_seasons_lose_their_suffix_and_later_ones_keep_a_readable_one() {
        assert_eq!(
            english_title(Some("Attack on Titan, season 1"), "Shingeki no Kyojin"),
            "Attack on Titan"
        );
        assert_eq!(
            english_title(Some("Attack on Titan, season 3"), "x"),
            "Attack on Titan Season 3"
        );
        assert_eq!(english_title(None, "Sousou no Frieren"), "Sousou no Frieren");
    }

    #[test]
    fn the_native_title_is_the_japanese_synonym_not_the_chinese_one() {
        let synonyms = vec!["进击的巨人".to_owned(), "進撃の巨人".to_owned(), "AoT".to_owned()];
        assert_eq!(native_title(&synonyms, None).as_deref(), Some("進撃の巨人"));
        assert_eq!(
            native_title(&[], Some("呪術廻戦 (アニメ)")).as_deref(),
            Some("呪術廻戦")
        );
    }

    #[test]
    fn the_country_comes_from_every_tag_not_just_the_kept_twelve() {
        let mut tags: Vec<String> = (0..30).map(|n| format!("tag {n}")).collect();
        assert_eq!(country(&tags), "JP");
        tags.push("chinese animation".to_owned());
        assert_eq!(country(&tags), "CN");
        assert_eq!(country(&["south korean production".to_owned()]), "KR");
        assert_eq!(
            chinese_title(&["Link Click".to_owned(), "时光代理人".to_owned()]).as_deref(),
            Some("时光代理人")
        );
    }

    #[test]
    fn every_genre_the_importer_gives_is_on_the_menu() {
        let every_tag: Vec<String> = [
            "shounen",
            "shoujo",
            "seinen",
            "josei",
            "isekai",
            "mecha",
            "action",
            "adventure",
            "fantasy",
            "science fiction",
            "sci-fi",
            "romance",
            "comedy",
            "drama",
            "slice of life",
            "sports",
            "mystery",
            "horror",
            "psychological",
            "supernatural",
            "music",
            "idols",
        ]
        .map(str::to_owned)
        .to_vec();
        for chunk in every_tag.chunks(3) {
            for genre in genres(chunk) {
                assert!(crate::support::genres::is_catalogue_genre(&genre), "{genre} is missing");
            }
        }
    }

    #[test]
    fn studios_and_kinds_read_like_names() {
        assert_eq!(studio_name("wit studio, inc."), "Wit Studio");
        assert_eq!(studio_name("mappa"), "MAPPA");
        assert_eq!(
            kind(&["anime character".to_owned(), "fictional human".to_owned()]).as_deref(),
            Some("Human")
        );
        assert_eq!(
            genres(&["action".to_owned(), "shounen".to_owned()]),
            vec!["Shonen", "Action"]
        );
    }
}
