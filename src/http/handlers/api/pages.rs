//! Track C (community): pages for the app, with the website's rules from `actions::pages`.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::pages::{self, PageForm, VerificationForm};
use crate::actions::posts::{self, Reader};
use crate::http::handlers::pages::managing;
use crate::models::{Page, User};

#[laravel::query]
pub struct Browse {
    #[validate(max_length(100))]
    q: Option<String>,
    #[validate(max_length(12))]
    kind: Option<String>,
    #[validate(max_length(64))]
    before: Option<String>,
}

#[laravel::query]
pub struct Older {
    before: Option<i64>,
}

pub async fn index(
    Authenticated(_user): Authenticated<User>,
    Query(browse): Query<Browse>,
) -> laravel::Result<Json<Value>> {
    let (data, next) = pages::browse(browse.kind.as_deref(), browse.q.as_deref(), browse.before.as_deref()).await?;
    Ok(Json(json!({ "data": data, "next": next })))
}

/// The pages the fan manages.
pub async fn mine(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    Ok(Json(json!({ "data": pages::managed_by(user.id).await? })))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<PageForm>,
) -> laravel::Result<Json<Value>> {
    let page = pages::start(&user, pages::settings(form)?).await?;
    Ok(Json(json!({ "page": pages::detail(&page) })))
}

pub async fn show(Authenticated(user): Authenticated<User>, page: Page) -> laravel::Result<Json<Value>> {
    visible(&page)?;
    Ok(Json(json!({
        "page": pages::detail(&page),
        "standing": pages::standing(page.id, Some(user.id)).await?,
    })))
}

pub async fn posts(
    Authenticated(user): Authenticated<User>,
    page: Page,
    Query(older): Query<Older>,
) -> laravel::Result<Json<posts::Feed>> {
    visible(&page)?;
    Ok(Json(
        posts::on_page(page.id, Reader::Fan(Some(user.id)), older.before).await?,
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    page: Page,
    Valid(form): Valid<PageForm>,
) -> laravel::Result<Json<Value>> {
    owning(&page, &user).await?;
    let saved = pages::update(&page, pages::settings(form)?).await?;
    let page = Page::find(page.id).await?.ok_or_else(|| laravel::abort(404))?;
    Ok(Json(json!({
        "page": pages::detail(&page),
        "unverified": saved.unverified,
        "request_withdrawn": saved.request_withdrawn,
    })))
}

pub async fn follow(Authenticated(user): Authenticated<User>, page: Page) -> laravel::Result<Json<Value>> {
    visible(&page)?;
    pages::follow(&page, &user).await?;
    following(&page, &user).await
}

pub async fn unfollow(Authenticated(user): Authenticated<User>, page: Page) -> laravel::Result<Json<Value>> {
    pages::unfollow(&page, &user).await?;
    following(&page, &user).await
}

/// Managers, for the page's managers only.
pub async fn managers(Authenticated(user): Authenticated<User>, page: Page) -> laravel::Result<Json<Value>> {
    managing(&page, &user).await?;
    Ok(Json(json!({
        "data": pages::managers(page.id).await?,
        "verifications": pages::verifications(page.id).await?,
    })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct NewManager {
    #[validate(required, max_length(31))]
    handle: String,
}

pub async fn add_manager(
    Authenticated(user): Authenticated<User>,
    page: Page,
    Valid(form): Valid<NewManager>,
) -> laravel::Result<Json<Value>> {
    owning(&page, &user).await?;
    pages::add_manager(&page, &form.handle).await?;
    Ok(Json(json!({ "data": pages::managers(page.id).await? })))
}

pub async fn remove_manager(
    Authenticated(user): Authenticated<User>,
    page: Page,
    Params((_, user_id)): Params<(String, i64)>,
) -> laravel::Result<Json<Value>> {
    let standing = managing(&page, &user).await?;
    found(pages::remove_manager(&page, &user, &standing, user_id).await?)
}

#[laravel::input]
#[validate(authenticated)]
pub struct Handover {
    #[validate(required, min_value(1))]
    user: i64,
}

pub async fn transfer(
    Authenticated(user): Authenticated<User>,
    page: Page,
    Valid(form): Valid<Handover>,
) -> laravel::Result<Json<Value>> {
    owning(&page, &user).await?;
    found(pages::transfer(&page, form.user).await?)
}

pub async fn request_verification(
    Authenticated(user): Authenticated<User>,
    page: Page,
    Valid(form): Valid<VerificationForm>,
) -> laravel::Result<Json<Value>> {
    owning(&page, &user).await?;
    pages::request_verification(&page, &user, form).await?;
    Ok(Json(json!({ "verifications": pages::verifications(page.id).await? })))
}

fn visible(page: &Page) -> laravel::Result<()> {
    match page.is_suspended() {
        true => Err(laravel::abort(404)),
        false => Ok(()),
    }
}

async fn owning(page: &Page, user: &User) -> laravel::Result<()> {
    match managing(page, user).await?.owns() {
        true => Ok(()),
        false => Err(laravel::abort(403)),
    }
}

async fn following(page: &Page, user: &User) -> laravel::Result<Json<Value>> {
    let page = Page::find(page.id).await?.ok_or_else(|| laravel::abort(404))?;
    let standing = pages::standing(page.id, Some(user.id)).await?;
    Ok(Json(
        json!({ "following": standing.following, "followers_count": page.followers_count }),
    ))
}

fn found(done: bool) -> laravel::Result<Json<Value>> {
    match done {
        true => Ok(Json(json!({ "ok": true }))),
        false => Err(laravel::abort(404)),
    }
}
