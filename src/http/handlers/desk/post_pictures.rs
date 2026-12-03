use laravel::auth::Authenticated;
use laravel::db;
use laravel::prelude::*;
use laravel::storage::FileResponse;

use crate::actions::post_pictures;
use crate::models::{DeskPolicy, Post, User};

/// One picture of a post, for staff reviewing it. A removed post's pictures, and a banned fan's,
/// are only on the private disk, so this is the one place they can still be seen.
pub async fn show(
    Authenticated(staff): Authenticated<User>,
    post: Post,
    Params((_, position)): Params<(i64, i16)>,
) -> laravel::Result<FileResponse> {
    staff.authorize(DeskPolicy::view_posts, ()).await?;

    let id = post.id;
    let Some(path) = db::query!("SELECT path FROM post_images WHERE post_id = {id} AND position = {position}")
        .scalar::<String>()
        .await?
    else {
        return Err(laravel::abort(404));
    };

    match post_pictures::locate(&path).await? {
        Some(disk) => Ok(disk.response(&path)?),
        None => Err(laravel::abort(404)),
    }
}
