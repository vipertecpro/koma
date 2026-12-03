use std::time::Instant;

use laravel::console::{Console, command};

use crate::catalogue::import;

/// Build the real anime catalogue from openly licensed sources: the anime-offline-database,
/// Wikidata and Wikipedia. Everything fetched is cached in storage/catalogue, so a second run is
/// instant. `koma:seed` loads the result.
#[command("koma:catalogue")]
pub async fn catalogue(
    /// How many series to keep, best documented first.
    #[arg(long, default_value_t = 3000)]
    series: usize,
    /// The most characters to keep per series.
    #[arg(long, default_value_t = 16)]
    cast: usize,
    console: &mut Console,
) -> laravel::Result<()> {
    let started = Instant::now();
    let report = import::run(series, cast, |line| console.info(line)).await?;

    console.success(format!(
        "{} series ({} with a Wikipedia synopsis, {} with a theme colour, {} with real places) and {} characters ({} with a birthday) from anime-offline-database release {} in {:.0}s.",
        report.series,
        report.with_synopsis,
        report.with_colour,
        report.with_places,
        report.characters,
        report.with_birthday,
        report.release,
        started.elapsed().as_secs_f64(),
    ));
    console.info("Run `scripts/db.sh koma:seed` to load it.");

    Ok(())
}
