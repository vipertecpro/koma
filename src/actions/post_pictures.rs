//! Where a post's pictures live. A live post's pictures are on the public disk, served by address
//! at `/storage/posts/…`. When staff remove a post, or ban its author, the pictures move to the
//! private disk, so the address stops answering wherever it was shared or cached. Staff still see
//! them through The Desk, and a restore or an unban moves them back.
//!
//! Each function is safe to run again: a picture already where it should be is left alone. So a
//! removal that failed halfway is finished by trying it again.

use laravel::db;
use laravel::storage::{self, Disk};

/// Takes these posts' pictures off the public disk.
pub async fn withhold(post_ids: &[i64]) -> laravel::Result<()> {
    let (public, private) = disks()?;
    let list = id_list(post_ids);
    let paths = db::query!("SELECT path FROM post_images WHERE post_id = ANY(string_to_array({list}, ',')::bigint[])")
        .select_as::<String>()
        .await?;
    for path in paths {
        if public.exists(&path).await? {
            public.move_to_disk(&private, &path).await?;
        }
    }

    Ok(())
}

/// Puts back the pictures of those of these posts anyone may see again: not removed, not by a
/// banned fan, not in a private or suspended club, and not on a suspended page.
pub async fn release(post_ids: &[i64]) -> laravel::Result<()> {
    let (public, private) = disks()?;
    let list = id_list(post_ids);
    let paths = db::query!(
        "SELECT i.path FROM post_images i JOIN posts p ON p.id = i.post_id JOIN users u ON u.id = p.user_id \
         LEFT JOIN clubs c ON c.id = p.club_id LEFT JOIN pages pg ON pg.id = p.page_id \
         WHERE i.post_id = ANY(string_to_array({list}, ',')::bigint[]) \
           AND p.removed_at IS NULL AND u.banned_at IS NULL \
           AND (c.id IS NULL OR (c.visibility = 'public' AND c.suspended_at IS NULL)) \
           AND (pg.id IS NULL OR pg.suspended_at IS NULL)"
    )
    .select_as::<String>()
    .await?;
    for path in paths {
        if private.exists(&path).await? {
            private.move_to_disk(&public, &path).await?;
        }
    }

    Ok(())
}

/// Every post a fan wrote, for withholding or releasing them all when the fan is banned or
/// unbanned.
pub async fn of_author(user_id: i64) -> laravel::Result<Vec<i64>> {
    db::query!("SELECT id FROM posts WHERE user_id = {user_id} AND images_count > 0")
        .select_as::<i64>()
        .await
}

/// The disk a picture is on now, if it's on either.
pub async fn locate(path: &str) -> laravel::Result<Option<Disk>> {
    let (public, private) = disks()?;
    if private.exists(path).await? {
        return Ok(Some(private));
    }

    Ok(public.exists(path).await?.then_some(public))
}

/// Deletes pictures wherever they are. A failure is logged rather than returned, so one stuck
/// file doesn't stop the rest; `koma:prune-pictures` sweeps up anything left.
pub async fn delete(paths: &[String]) {
    let Ok((public, private)) = disks() else {
        return;
    };
    for path in paths {
        for disk in [&public, &private] {
            let gone = match disk.exists(path).await {
                Ok(true) => disk.delete(path).await,
                Ok(false) => Ok(()),
                Err(error) => Err(error),
            };
            if let Err(error) = gone {
                tracing::warn!(%path, %error, "Could not delete a post picture");
            }
        }
    }
}

fn disks() -> laravel::Result<(Disk, Disk)> {
    Ok((storage::disk("public")?, storage::disk("local")?))
}

fn id_list(ids: &[i64]) -> String {
    ids.iter().map(i64::to_string).collect::<Vec<_>>().join(",")
}
