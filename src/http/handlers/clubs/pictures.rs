use laravel::auth::{Auth, Authenticated};
use laravel::db;
use laravel::prelude::*;
use laravel::storage::FileResponse;

use crate::actions::post_pictures;
use crate::actions::posts::{self, Reader};
use crate::models::User;

/// `/p/{post}/pictures/{position}`: a picture of a post in a private club, for someone who may
/// read the post. The post is read through `posts::find`, so the club's rule decides: a fan who
/// left the club, or never joined, gets not found, and so does everyone signed out.
pub async fn show(auth: Auth<User>, Params((id, position)): Params<(i64, i16)>) -> laravel::Result<FileResponse> {
    serve(auth.user().await?.map(|viewer| viewer.id), id, position).await
}

/// The same picture for the app, which sends its token rather than a session cookie.
pub async fn show_api(
    Authenticated(user): Authenticated<User>,
    Params((id, position)): Params<(i64, i16)>,
) -> laravel::Result<FileResponse> {
    serve(Some(user.id), id, position).await
}

async fn serve(viewer: Option<i64>, id: i64, position: i16) -> laravel::Result<FileResponse> {
    // `reveal`: the spoiler shield covers a post on the page, not its pictures' addresses, which
    // are only ever handed out with the post uncovered.
    let Some(post) = posts::find(id, Reader::Fan(viewer), true).await? else {
        return Err(laravel::abort(404));
    };
    if post.removed.is_some() || post.club.is_none() {
        return Err(laravel::abort(404));
    }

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
