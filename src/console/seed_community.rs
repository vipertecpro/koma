use std::time::Instant;

use laravel::config::app::Environment;
use laravel::console::{Console, command};

use crate::seeding::community;

/// Replace the community (friendships, clubs, pages, events, listings) without touching the
/// fans, catalogue or posts. `koma:seed` runs this too, at the end.
#[command("koma:seed-community")]
pub async fn seed_community(
    /// The random seed. The same seed always produces the same rows.
    #[arg(long, default_value_t = 2026)]
    seed: u64,
    console: &mut Console,
) -> laravel::Result<()> {
    let environment = &laravel::config().app.env;
    if !matches!(environment, Environment::Local | Environment::Testing) {
        return Err(laravel::Error::msg(format!(
            "koma:seed-community replaces community data, so it only runs with APP_ENV=local or testing (this is {}).",
            environment.as_str()
        )));
    }

    let users = laravel::db::query!("SELECT count(*) FROM users")
        .scalar::<i64>()
        .await?
        .unwrap_or(0) as u64;
    let started = Instant::now();
    let report = community::seed(users, seed).await?;
    console.success(format!("{report:?} in {:.2}s.", started.elapsed().as_secs_f64()));

    Ok(())
}
