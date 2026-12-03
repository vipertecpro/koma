//! Track C (community): clubs in The Desk. Staff with content moderation review and suspend
//! clubs; staff who moderate people may hand a club to another member when its owner is gone or
//! misbehaving. Both are audited inside the same transaction as the change.

use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::ValidRequest;

use crate::actions::clubs;
use crate::actions::posts::{self, Reader};
use crate::models::{Club, DeskPolicy, Hosted, User};

#[laravel::query]
pub struct Filters {
    #[default]
    #[validate(max_length(100))]
    q: String,
    /// "suspended" for suspended clubs only.
    #[default]
    state: String,
    before: Option<i64>,
}

pub async fn index(Authenticated(staff): Authenticated<User>, Query(filters): Query<Filters>) -> laravel::Result<Page> {
    staff.authorize(DeskPolicy::view_posts, ()).await?;
    let suspended = filters.state == "suspended";
    let (rows, next) = clubs::for_desk(Some(&filters.q), suspended, filters.before).await?;

    Ok(inertia::render(
        "Desk/Clubs/Index",
        props! {
            clubs => rows.iter().map(|row| serde_json::json!({
                "id": row.id,
                "slug": row.slug,
                "name": row.name,
                "private": row.private,
                "members_count": row.members_count,
                "suspended": row.suspended,
                "owner": row.owner_handle,
                "created": row.created_at.strftime("%-d %b %Y").to_string(),
            })).collect::<Vec<_>>(),
            next,
            filters => serde_json::json!({ "q": filters.q, "state": if suspended { "suspended" } else { "" } }),
        },
    ))
}

/// One club, as staff see it: including private and suspended clubs' posts.
pub async fn show(Authenticated(staff): Authenticated<User>, Params(id): Params<i64>) -> laravel::Result<Page> {
    staff.authorize(DeskPolicy::view_posts, ()).await?;
    let Some(club) = Club::find(id).await? else {
        return Err(laravel::abort(404));
    };
    let suspended_by = match club.suspended_by {
        Some(id) => User::find(id).await?.map(|user| user.handle),
        None => None,
    };
    let can_transfer = staff.can(DeskPolicy::moderate_people, ()).await?;

    Ok(inertia::render(
        "Desk/Clubs/Show",
        props! {
            club => serde_json::json!({
                "id": club.id,
                "detail": clubs::detail(&club).await?,
                "suspension": club.suspended_at.map(|at: Timestamp| serde_json::json!({
                    "at": at.strftime("%-d %b %Y, %H:%M UTC").to_string(),
                    "by": suspended_by,
                    "reason": club.suspension_reason,
                })),
            }),
            team => clubs::team(club.id).await?,
            requests_count => clubs::requests_count(club.id).await?,
            posts => posts::in_club(club.id, Reader::Staff, None).await?.posts,
            can_transfer,
        },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Suspension {
    #[validate(required, max_length(300))]
    reason: String,
}

pub async fn suspend(
    Authenticated(staff): Authenticated<User>,
    Params(id): Params<i64>,
    request: ValidRequest<Suspension>,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::view_posts, ()).await?;
    let club = Club::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    staff
        .authorize(DeskPolicy::act_on_hosted, &Hosted::club(id, staff.id, false).await?)
        .await?;
    clubs::suspend(&staff, &club, request.reason.trim(), request.request()).await?;

    Ok(Redirect::back().with("status", "Club suspended."))
}

pub async fn unsuspend(
    Authenticated(staff): Authenticated<User>,
    Params(id): Params<i64>,
    request: Request,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::view_posts, ()).await?;
    let club = Club::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    staff
        .authorize(DeskPolicy::act_on_hosted, &Hosted::club(id, staff.id, true).await?)
        .await?;
    clubs::unsuspend(&staff, &club, &request).await?;

    Ok(Redirect::back().with("status", "Club restored."))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Handover {
    /// The handle of the member who becomes the owner, with or without the @.
    #[validate(required, max_length(31))]
    handle: String,
    #[validate(required, max_length(300))]
    reason: String,
}

pub async fn transfer(
    Authenticated(staff): Authenticated<User>,
    Params(id): Params<i64>,
    request: ValidRequest<Handover>,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::moderate_people, ()).await?;
    let club = Club::find(id).await?.ok_or_else(|| laravel::abort(404))?;
    staff
        .authorize(DeskPolicy::act_on_hosted, &Hosted::club(id, staff.id, false).await?)
        .await?;
    let handle = request.handle.trim().trim_start_matches('@').to_lowercase();
    let member = User::query().filter(User::handle.eq(&handle)).first().await?;
    let Some(member) = member else {
        laravel::validation::invalid!(handle => "Nobody has that handle.");
    };
    let to = member.id;
    if to == staff.id {
        laravel::validation::invalid!(handle => "Another staff member has to hand a club to you.");
    }
    let in_club = db::query!("SELECT count(*) FROM club_members WHERE club_id = {id} AND user_id = {to}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);
    if in_club == 0 {
        laravel::validation::invalid!(handle => format!("@{handle} isn't a member of this club."));
    }
    clubs::transfer(
        &club,
        member.id,
        Some((&staff, request.reason.trim(), request.request())),
    )
    .await?;

    Ok(Redirect::back().with("status", format!("@{handle} owns the club now.")))
}
