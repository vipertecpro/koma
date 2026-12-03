//! Track C (community): pages in The Desk. Staff who verify people also verify pages, from the
//! owner's request and its evidence; staff with content moderation suspend pages. Every decision
//! is audited inside the same transaction as the change.

use laravel::auth::Authenticated;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::ValidRequest;

use crate::actions::pages;
use crate::actions::posts::{self, Reader};
use crate::models::{DeskPolicy, Hosted, Page, User};

#[laravel::query]
pub struct Filters {
    #[default]
    #[validate(max_length(100))]
    q: String,
    /// "waiting", "verified" or "suspended"; anything else lists every page.
    #[default]
    #[validate(max_length(12))]
    state: String,
    before: Option<i64>,
}

/// Either permission opens the list: verifiers come for the queue, moderators for the rest.
async fn may_open(staff: &User) -> laravel::Result<(bool, bool)> {
    let verify = staff.can(DeskPolicy::verify_people, ()).await?;
    let moderate = staff.can(DeskPolicy::view_posts, ()).await?;
    if !verify && !moderate {
        staff.authorize(DeskPolicy::verify_people, ()).await?;
    }
    Ok((verify, moderate))
}

pub async fn index(
    Authenticated(staff): Authenticated<User>,
    Query(filters): Query<Filters>,
) -> laravel::Result<InertiaPage> {
    may_open(&staff).await?;
    let state = match filters.state.as_str() {
        "waiting" | "verified" | "suspended" => filters.state.as_str(),
        _ => "",
    };
    let (rows, next) = pages::for_desk(Some(&filters.q), state, filters.before).await?;

    Ok(inertia::render(
        "Desk/Pages/Index",
        props! {
            pages => rows.iter().map(|row| serde_json::json!({
                "id": row.id,
                "slug": row.slug,
                "name": row.name,
                "kind": row.kind,
                "followers_count": row.followers_count,
                "verified": row.verified,
                "suspended": row.suspended,
                "waiting": row.waiting,
                "owner": row.owner_handle,
                "created": row.created_at.strftime("%-d %b %Y").to_string(),
            })).collect::<Vec<_>>(),
            next,
            filters => serde_json::json!({ "q": filters.q, "state": state }),
        },
    ))
}

/// One page as staff see it, with its managers, its requests and its latest posts, even while
/// suspended.
pub async fn show(Authenticated(staff): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<InertiaPage> {
    let (can_verify, can_moderate) = may_open(&staff).await?;
    let page = Page::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    let suspended_by = match page.suspended_by {
        Some(id) => User::find(id).await?.map(|user| user.handle),
        None => None,
    };

    Ok(inertia::render(
        "Desk/Pages/Show",
        props! {
            page => serde_json::json!({
                "id": page.id,
                "detail": pages::detail(&page),
                "suspension": page.suspended_at.map(|at: Timestamp| serde_json::json!({
                    "at": at.strftime("%-d %b %Y, %H:%M UTC").to_string(),
                    "by": suspended_by,
                    "reason": page.suspension_reason,
                })),
            }),
            managers => pages::managers(page.id).await?,
            verifications => pages::verifications(page.id).await?,
            posts => posts::on_page(page.id, Reader::Staff, None).await?.posts,
            can_verify,
            can_moderate,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Review {
    #[validate(required, one_of("approve", "decline"))]
    decision: String,
    /// Shown to the owner with the answer.
    #[validate(max_length(300))]
    note: Option<String>,
}

pub async fn review(
    Authenticated(staff): Authenticated<User>,
    Params(id): Params<i64>,
    request: ValidRequest<Review>,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::verify_people, ()).await?;
    let page = Page::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    staff
        .authorize(DeskPolicy::act_on_hosted, &Hosted::page(id, staff.id, false).await?)
        .await?;
    let approve = request.decision == "approve";
    let note = request.note.clone().unwrap_or_default();
    if !pages::review(&staff, &page, approve, &note, request.request()).await? {
        return Ok(Redirect::back().with("status", "That request was already answered."));
    }

    Ok(Redirect::back().with("status", if approve { "Page verified." } else { "Request declined." }))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Reason {
    #[validate(required, max_length(300))]
    reason: String,
}

pub async fn unverify(
    Authenticated(staff): Authenticated<User>,
    Params(id): Params<i64>,
    request: ValidRequest<Reason>,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::verify_people, ()).await?;
    let page = Page::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    staff
        .authorize(DeskPolicy::act_on_hosted, &Hosted::page(id, staff.id, false).await?)
        .await?;
    pages::unverify(&staff, &page, request.reason.trim(), request.request()).await?;

    Ok(Redirect::back().with("status", "Badge removed."))
}

pub async fn suspend(
    Authenticated(staff): Authenticated<User>,
    Params(id): Params<i64>,
    request: ValidRequest<Reason>,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::view_posts, ()).await?;
    let page = Page::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    staff
        .authorize(DeskPolicy::act_on_hosted, &Hosted::page(id, staff.id, false).await?)
        .await?;
    pages::suspend(&staff, &page, request.reason.trim(), request.request()).await?;

    Ok(Redirect::back().with("status", "Page suspended."))
}

pub async fn unsuspend(
    Authenticated(staff): Authenticated<User>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::view_posts, ()).await?;
    let page = Page::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    staff
        .authorize(DeskPolicy::act_on_hosted, &Hosted::page(id, staff.id, true).await?)
        .await?;
    pages::unsuspend(&staff, &page, &request).await?;

    Ok(Redirect::back().with("status", "Page restored."))
}
