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
