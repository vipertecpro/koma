use std::time::Instant;

use laravel::console::{Console, clap, command};

use crate::seeders::fans::{self, Profile};

#[derive(Clone, Copy, Debug, clap::ValueEnum)]
pub enum SeedProfile {
    /// 2,000 fans, for everyday work
    Dev,
    /// 1,000,000 fans, what the benchmarks use
    Showcase,
}

/// Replace the database's fans with generated ones, streamed in with Postgres COPY.
#[command("koma:seed")]
pub async fn seed(
    /// How much data to generate.
    #[arg(long, value_enum, default_value_t = SeedProfile::Dev)]
    profile: SeedProfile,
    /// Override the profile's number of fans.
    #[arg(long)]
    users: Option<u64>,
    /// Override the profile's average follows per fan.
    #[arg(long)]
    follows: Option<u64>,
    /// Parallel database connections.
    #[arg(long, default_value_t = 8)]
    workers: usize,
    /// The random seed. The same seed always produces the same rows.
    #[arg(long, default_value_t = 2026)]
    seed: u64,
    console: &mut Console,
) -> laravel::Result<()> {
    let profile = match profile {
        SeedProfile::Dev => Profile::Dev,
        SeedProfile::Showcase => Profile::Showcase,
    };
    let total = users.unwrap_or(profile.users());

    // One bcrypt hash at cost 12 takes a fraction of a second; a million of them would take days...
    let hashing = Instant::now();
    let password = laravel::hash::make(fans::PASSWORD).await?.into_string();
    console.info(format!(
        "Hashed the shared password once in {} ms.",
        hashing.elapsed().as_millis()
    ));

    console.info(format!("Seeding {total} fans over {workers} connections..."));

    let started = Instant::now();
    let report = fans::seed_users(total, workers, seed, &password).await?;
    let seconds = started.elapsed().as_secs_f64();
    fans::seed_staff().await?;

    console.success(format!(
        "{} fans in {seconds:.2}s ({:.0} rows/s, {} connections). Demo login: {} / {}",
        report.users,
        report.users as f64 / seconds.max(0.001),
        report.workers,
        fans::DEMO_EMAIL,
        fans::PASSWORD,
    ));

    let per_fan = follows.unwrap_or(profile.follows_per_fan());
    console.info(format!("Following: about {per_fan} follows per fan..."));
    let started = Instant::now();
    let written = fans::seed_follows(total, per_fan, workers, seed).await?;
    let seconds = started.elapsed().as_secs_f64();
    console.success(format!(
        "{written} follows in {seconds:.2}s ({:.0} rows/s), counters updated.",
        written as f64 / seconds.max(0.001)
    ));

    Ok(())
}
