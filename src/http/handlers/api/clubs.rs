//! Track C (community): clubs for the app. The same rules as the website, from `actions::clubs`;
//! every route that names a fan or a notice looks it up inside the club in the address.

use laravel::auth::Authenticated;
use laravel::prelude::*;
use serde_json::{Value, json};

use crate::actions::blocks::Visibility;
use crate::actions::clubs::{self, ClubForm, Joined, NoticeForm, Role, Standing};
use crate::actions::posts::{self, Reader};
use crate::models::{Club, User};

#[laravel::query]
pub struct Browse {
    #[validate(max_length(100))]
    q: Option<String>,
    #[validate(max_length(64))]
    before: Option<String>,
}

#[laravel::query]
pub struct Older {
    before: Option<i64>,
}

#[laravel::query]
pub struct Cursor {
    #[validate(max_length(64))]
    before: Option<String>,
}

pub async fn index(
    Authenticated(_user): Authenticated<User>,
    Query(browse): Query<Browse>,
) -> laravel::Result<Json<Value>> {
    let (data, next) = clubs::browse(browse.q.as_deref(), browse.before.as_deref()).await?;
    Ok(Json(json!({ "data": data, "next": next })))
}

pub async fn mine(Authenticated(user): Authenticated<User>) -> laravel::Result<Json<Value>> {
    Ok(Json(json!({ "data": clubs::mine(user.id).await? })))
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Valid(form): Valid<ClubForm>,
) -> laravel::Result<Json<Value>> {
    let club = clubs::start(&user, clubs::settings(form).await?).await?;
    Ok(Json(json!({ "club": clubs::detail(&club).await? })))
}

/// A club as the app's club screen shows it. Inside a private club only members get the notices
/// and the team; the posts are a separate call with the same rule.
pub async fn show(Authenticated(user): Authenticated<User>, club: Club) -> laravel::Result<Json<Value>> {
    let standing = visible(&club, &user).await?;
    let readable = clubs::can_read(&club, &standing);
    let (notices, team) = match readable {
        true => (clubs::notices(club.id).await?, clubs::team(club.id).await?),
        false => (Vec::new(), Vec::new()),
    };
    let requests_count = match standing.moderates() {
        true => Some(clubs::requests_count(club.id).await?),
        false => None,
    };

    Ok(Json(json!({
        "club": clubs::detail(&club).await?,
        "standing": standing,
        "readable": readable,
        "notices": notices,
        "team": team,
        "requests_count": requests_count,
    })))
}

pub async fn posts(
    Authenticated(user): Authenticated<User>,
    club: Club,
    Query(older): Query<Older>,
) -> laravel::Result<Json<posts::Feed>> {
    readable(&club, &user).await?;
    Ok(Json(
        posts::in_club(club.id, Reader::Fan(Some(user.id)), older.before).await?,
    ))
}

pub async fn members(
    Authenticated(user): Authenticated<User>,
    club: Club,
    Query(cursor): Query<Cursor>,
) -> laravel::Result<Json<Value>> {
    readable(&club, &user).await?;
    let (mut data, next) = clubs::members(club.id, cursor.before.as_deref()).await?;
    // Track B: members a block stands between with the reader are left out, as on followers.
    // The manage page lists everyone, since moderators may need to remove someone they blocked.
    let visibility = Visibility::of(Some(user.id)).await?;
    data.retain(|member| !visibility.hides(member.person.id));
    Ok(Json(json!({ "data": data, "next": next })))
}

pub async fn update(
    Authenticated(user): Authenticated<User>,
    club: Club,
    Valid(form): Valid<ClubForm>,
) -> laravel::Result<Json<Value>> {
    if !moderating(&club, &user).await?.owns() {
        return Err(laravel::abort(403));
    }
    clubs::update(&club, clubs::settings(form).await?).await?;
    let club = Club::find(club.id).await?.ok_or_else(|| laravel::abort(404))?;
    Ok(Json(json!({ "club": clubs::detail(&club).await? })))
}

#[laravel::input]
#[validate(authenticated)]
pub struct JoinForm {
    #[validate(max_length(600))]
    message: Option<String>,
}

pub async fn join(
    Authenticated(user): Authenticated<User>,
    club: Club,
    Valid(form): Valid<JoinForm>,
) -> laravel::Result<Json<Value>> {
    visible(&club, &user).await?;
    let joined = clubs::join(&club, &user, form.message.as_deref().unwrap_or_default()).await?;
    let status = match joined {
        Joined::Member => "joined",
        Joined::Requested => "requested",
        Joined::Already => "already",
    };
    Ok(Json(
        json!({ "status": status, "standing": clubs::standing(club.id, Some(user.id)).await? }),
    ))
}

pub async fn leave(Authenticated(user): Authenticated<User>, club: Club) -> laravel::Result<Json<Value>> {
    visible(&club, &user).await?;
    clubs::leave(&club, &user).await?;
    Ok(Json(
        json!({ "standing": clubs::standing(club.id, Some(user.id)).await? }),
    ))
}

pub async fn requests(Authenticated(user): Authenticated<User>, club: Club) -> laravel::Result<Json<Value>> {
    moderating(&club, &user).await?;
    Ok(Json(json!({ "data": clubs::requests(club.id).await? })))
}

pub async fn approve(
    Authenticated(user): Authenticated<User>,
    club: Club,
    Params((_, fan_id)): Params<(String, i64)>,
) -> laravel::Result<Json<Value>> {
    moderating(&club, &user).await?;
    found(clubs::approve(&club, fan_id).await?)
}

pub async fn decline(
    Authenticated(user): Authenticated<User>,
    club: Club,
    Params((_, fan_id)): Params<(String, i64)>,
) -> laravel::Result<Json<Value>> {
    moderating(&club, &user).await?;
    found(clubs::decline(&club, fan_id).await?)
}

#[laravel::input]
#[validate(authenticated)]
pub struct RoleForm {
    #[validate(required, one_of("moderator", "member"))]
    role: String,
}

pub async fn set_role(
    Authenticated(user): Authenticated<User>,
    club: Club,
    Params((_, fan_id)): Params<(String, i64)>,
    Valid(form): Valid<RoleForm>,
) -> laravel::Result<Json<Value>> {
    let standing = moderating(&club, &user).await?;
    let role = Role::parse(&form.role).ok_or_else(|| laravel::abort(422))?;
    found(clubs::set_role(&club, &standing, fan_id, role).await?)
}

pub async fn expel(
    Authenticated(user): Authenticated<User>,
    club: Club,
    Params((_, fan_id)): Params<(String, i64)>,
) -> laravel::Result<Json<Value>> {
    let standing = moderating(&club, &user).await?;
    found(clubs::expel(&club, &standing, user.id, fan_id).await?)
}

pub async fn post_notice(
    Authenticated(user): Authenticated<User>,
    club: Club,
    Valid(form): Valid<NoticeForm>,
) -> laravel::Result<Json<Value>> {
    moderating(&club, &user).await?;
    let id = clubs::post_notice(&club, &user, form).await?;
    Ok(Json(json!({ "id": id })))
}

pub async fn delete_notice(
    Authenticated(user): Authenticated<User>,
    club: Club,
    Params((_, notice_id)): Params<(String, i64)>,
) -> laravel::Result<Json<Value>> {
    moderating(&club, &user).await?;
    found(clubs::delete_notice(&club, notice_id).await?)
}

#[laravel::input]
#[validate(authenticated)]
pub struct Handover {
    #[validate(required, min_value(1))]
    user: i64,
}

pub async fn transfer(
    Authenticated(user): Authenticated<User>,
    club: Club,
    Valid(form): Valid<Handover>,
) -> laravel::Result<Json<Value>> {
    if !moderating(&club, &user).await?.owns() {
        return Err(laravel::abort(403));
    }
    found(clubs::transfer(&club, form.user, None).await?)
}

async fn visible(club: &Club, user: &User) -> laravel::Result<Standing> {
    crate::http::handlers::clubs::standing_in(club, user).await
}

async fn readable(club: &Club, user: &User) -> laravel::Result<Standing> {
    let standing = visible(club, user).await?;
    match clubs::can_read(club, &standing) {
        true => Ok(standing),
        false => Err(laravel::abort(404)),
    }
}

async fn moderating(club: &Club, user: &User) -> laravel::Result<Standing> {
    crate::http::handlers::clubs::moderating(club, user).await
}

fn found(done: bool) -> laravel::Result<Json<Value>> {
    match done {
        true => Ok(Json(json!({ "ok": true }))),
        false => Err(laravel::abort(404)),
    }
}
