/// The genres and interests a fan picks while joining. They shape suggestions now and the feed
/// once posts exist.
pub const GENRES: &[&str] = &[
    "Shonen",
    "Shojo",
    "Seinen",
    "Josei",
    "Isekai",
    "Mecha",
    "Slice of life",
    "Sports",
    "Romance",
    "Fantasy",
    "Sci-fi",
    "Horror",
    "Mystery",
    "Comedy",
    "Music and idols",
    "Sakuga",
    "Manga",
    "Light novels",
    "Cosplay",
    "Fan art",
    "Figures and merch",
    "VTubers",
    "Retro anime",
    "Movies",
];

pub fn is_known(genre: &str) -> bool {
    GENRES.contains(&genre)
}

/// The genres a series can have: every name the catalogue importer's tag map produces, in the
/// order Browse's menu shows them. The onboarding interests above are a different list (they
/// include things like cosplay and figures, which aren't genres of a show).
pub const CATALOGUE_GENRES: &[&str] = &[
    "Action",
    "Adventure",
    "Comedy",
    "Drama",
    "Fantasy",
    "Romance",
    "Sci-fi",
    "Slice of life",
    "Mystery",
    "Supernatural",
    "Psychological",
    "Horror",
    "Sports",
    "Music and idols",
    "Mecha",
    "Isekai",
    "Shonen",
    "Shojo",
    "Seinen",
    "Josei",
];

pub fn is_catalogue_genre(genre: &str) -> bool {
    CATALOGUE_GENRES.contains(&genre)
}
