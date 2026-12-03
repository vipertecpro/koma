//! Track C (community): pages for studios, creators and fan groups, and running them. Who may see
//! and do what is decided in `actions::pages`.

use laravel::auth::{Auth, Authenticated};
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;

use crate::actions::events;
use crate::actions::pages::{self, PageForm, Standing, VerificationForm};
use crate::actions::posts::{self, Reader};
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

/// `/pages`: the most-followed pages first, by kind or name, and the pages you manage.
pub async fn index(auth: Auth<User>, Query(browse): Query<Browse>) -> laravel::Result<InertiaPage> {
    let viewer = auth.user().await?;
    let kind = browse.kind.as_deref().filter(|kind| pages::KINDS.contains(kind));
    let (found, next) = pages::browse(kind, browse.q.as_deref(), browse.before.as_deref()).await?;
    let mine = match &viewer {
        Some(viewer) => pages::managed_by(viewer.id).await?,
        None => Vec::new(),
    };

    Ok(inertia::render(
        "Pages/Index",
        props! {
            pages => inertia::merge(found),
            next,
            q => browse.q.unwrap_or_default(),
            kind => kind.unwrap_or_default(),
            mine,
        },
    ))
}

pub async fn create(Authenticated(_user): Authenticated<User>) -> laravel::Result<InertiaPage> {
    Ok(inertia::render(
        "Pages/Create",
        props! { max_owned => pages::MAX_OWNED },
    ))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<PageForm>,
) -> laravel::Result<Redirect> {
    let page = pages::start(&user, pages::settings(form)?).await?;

    Ok(Redirect::to(format!("/pages/{}", page.slug)).with("status", "Your page is up."))
}

#[laravel::query]
pub struct Reading {
    before: Option<i64>,
}

/// `/pages/{slug}`: the page and its posts, for everyone. A suspended page is gone.
pub async fn show(auth: Auth<User>, page: Page, Query(reading): Query<Reading>) -> laravel::Result<InertiaPage> {
    if page.is_suspended() {
        return Err(laravel::abort(404));
    }
    let viewer = auth.user().await?.map(|viewer| viewer.id);
    let standing = pages::standing(page.id, viewer).await?;
    let feed = posts::on_page(page.id, Reader::Fan(viewer), reading.before).await?;

    Ok(inertia::render(
        "Pages/Show",
        props! {
            page => pages::detail(&page),
            standing,
            posts => inertia::merge(feed.posts),
            older => feed.next,
            events => events::hosted_by(None, Some(page.id), Reader::Fan(viewer)).await?,
        },
    ))
}

/// The signed-in fan's standing on a page they manage. Anyone else, and everyone while the page
/// is suspended, gets not found.
pub(crate) async fn managing(page: &Page, user: &User) -> laravel::Result<Standing> {
    if page.is_suspended() {
        return Err(laravel::abort(404));
    }
    let standing = pages::standing(page.id, Some(user.id)).await?;
    match standing.manages() {
        true => Ok(standing),
        false => Err(laravel::abort(404)),
    }
}

/// The owner's standing, or forbidden for a manager who isn't the owner.
async fn owning(page: &Page, user: &User) -> laravel::Result<Standing> {
    let standing = managing(page, user).await?;
    match standing.owns() {
        true => Ok(standing),
        false => Err(laravel::abort(403)),
    }
}

/// `/pages/{slug}/manage`: managers see who else posts as the page; the owner also edits it,
/// adds and removes managers, hands it over and asks for verification.
pub async fn edit(Authenticated(user): Authenticated<User>, page: Page) -> laravel::Result<InertiaPage> {
    let standing = managing(&page, &user).await?;

    Ok(inertia::render(
        "Pages/Manage",
        props! {
            page => pages::detail(&page),
            standing,
            managers => pages::managers(page.id).await?,
            verifications => pages::verifications(page.id).await?,
            max_managers => pages::MAX_MANAGERS,
        },
    ))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    page: Page,
    Valid(form): Valid<PageForm>,
) -> laravel::Result<Redirect> {
    owning(&page, &user).await?;
    let saved = pages::update(&page, pages::settings(form)?).await?;
    let status = match (saved.unverified, saved.request_withdrawn) {
        (true, _) => "Saved. A new name needs verifying again, so the badge is off for now.",
        (false, true) => "Saved. Staff hadn't checked the new name yet, so ask for the badge again.",
        (false, false) => "Saved.",
    };

    Ok(Redirect::back().with("status", status))
}

/// Following and unfollowing. Anyone signed in may follow a page they can see.
pub async fn follow(Authenticated(user): Authenticated<User>, page: Page) -> laravel::Result<Redirect> {
    if page.is_suspended() {
        return Err(laravel::abort(404));
    }
    pages::follow(&page, &user).await?;

    Ok(Redirect::back())
}

pub async fn unfollow(Authenticated(user): Authenticated<User>, page: Page) -> laravel::Result<Redirect> {
    pages::unfollow(&page, &user).await?;

    Ok(Redirect::back())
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
) -> laravel::Result<Redirect> {
    owning(&page, &user).await?;
    let person = pages::add_manager(&page, &form.handle).await?;

    Ok(Redirect::back().with("status", format!("@{} can post as the page now.", person.handle)))
}

/// The owner removing a manager, or a manager stepping down.
pub async fn remove_manager(
    Authenticated(user): Authenticated<User>,
    page: Page,
    Params((_, user_id)): Params<(String, i64)>,
) -> laravel::Result<Redirect> {
    let standing = managing(&page, &user).await?;
    if !pages::remove_manager(&page, &user, &standing, user_id).await? {
        return Err(laravel::abort(404));
    }
    let to = match user_id == user.id {
        true => format!("/pages/{}", page.slug),
        false => format!("/pages/{}/manage", page.slug),
    };

    Ok(Redirect::to(to).with("status", "Removed."))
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
) -> laravel::Result<Redirect> {
    owning(&page, &user).await?;
    if !pages::transfer(&page, form.user).await? {
        return Err(laravel::abort(404));
    }

    Ok(Redirect::back().with("status", "The page has a new owner."))
}

pub async fn request_verification(
    Authenticated(user): Authenticated<User>,
    page: Page,
    Valid(form): Valid<VerificationForm>,
) -> laravel::Result<Redirect> {
    owning(&page, &user).await?;
    pages::request_verification(&page, &user, form).await?;

    Ok(Redirect::back().with("status", "Sent. Staff will look at it soon."))
}
