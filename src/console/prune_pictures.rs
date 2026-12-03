use std::collections::HashSet;
use std::time::Duration;

use laravel::console::{Console, command};
use laravel::db;
use laravel::storage;
use laravel::stream::TryStreamExt;

/// Deletes post pictures no post points at: what an upload that failed halfway, or a delete
/// whose file couldn't be removed, left behind. Runs weekly. A post's files are written before
/// its row, so files younger than `--minutes` are left alone in case their post is still being
/// saved.
#[command("koma:prune-pictures")]
pub async fn prune_pictures(
    console: &mut Console,
    #[arg(long, value_name = "MINUTES", default_value_t = 60)] minutes: u64,
) -> laravel::Result<()> {
    let grace = Duration::from_secs(minutes * 60);
    let mut deleted = 0;

    for name in ["public", "local"] {
        let disk = storage::disk(name)?;
        if !disk.directory_exists("posts").await? {
            continue;
        }
        let files: Vec<String> = disk.files("posts").try_collect().await?;
        for batch in files.chunks(1_000) {
            // Picture names are random letters and digits, so a comma never appears in one.
            let list = batch.join(",");
            let kept: HashSet<String> =
                db::query!("SELECT path FROM post_images WHERE path = ANY(string_to_array({list}, ','))")
                    .select_as::<String>()
                    .await?
                    .into_iter()
                    .collect();
            for path in batch.iter().filter(|path| !kept.contains(*path)) {
                let old = disk
                    .last_modified(path)
                    .await?
                    .is_some_and(|at| at.elapsed().is_ok_and(|age| age >= grace));
                if old {
                    disk.delete(path).await?;
                    deleted += 1;
                }
            }
        }
    }

    console.success(format!("Deleted {deleted} pictures no post uses."));

    Ok(())
}
