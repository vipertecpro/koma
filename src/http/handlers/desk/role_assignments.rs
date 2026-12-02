use laravel::auth::Authenticated;
use laravel::db;
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use laravel::validation::invalid;
use serde_json::json;

use crate::actions::audit;
use crate::models::{DeskPolicy, Role, User};

#[laravel::input]
#[validate(authenticated)]
pub struct Assignment {
    #[transform(lowercase)]
    #[validate(required, max_length(30))]
    handle: String,
}

pub async fn store(
    Authenticated(staff): Authenticated<User>,
    role: Role,
    request: ValidRequest<Assignment>,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::manage_roles, ()).await?;

    let handle = request.handle.trim_start_matches('@').to_owned();
    let Some(user) = User::first_where(User::handle.eq(handle.as_str())).await? else {
        invalid!(handle => format!("Nobody is called @{handle}."));
    };

    let (user_id, role_id, granted_by) = (user.id, role.id, staff.id);
    db::query!(
        "INSERT INTO role_user (user_id, role_id, granted_by) VALUES ({user_id}, {role_id}, {granted_by}) \
         ON CONFLICT DO NOTHING"
    )
    .insert()
    .await?;
    audit::record(
        &staff,
        "role.granted",
        ("user", user.id),
        json!({ "role": role.slug }),
        Some(request.request()),
    )
    .await?;

    Ok(Redirect::back().with("status", format!("@{} is now {}.", user.handle, role.name)))
}

/// Removes a role from someone. The last owner can't be removed.
pub async fn destroy(
    Authenticated(staff): Authenticated<User>,
    Params((role_id, user_id)): Params<(i64, i64)>,
    request: Request,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::manage_roles, ()).await?;

    let Some(role) = Role::find(role_id).await? else {
        return Err(laravel::abort(404));
    };

    if role.slug == "owner" {
        let owners = db::query!("SELECT count(*) FROM role_user WHERE role_id = {role_id}")
            .scalar::<i64>()
            .await?
            .unwrap_or(0);

        if owners <= 1 {
            return Ok(Redirect::back().with("status", "Koma needs at least one owner."));
        }
    }

    db::query!("DELETE FROM role_user WHERE role_id = {role_id} AND user_id = {user_id}")
        .delete()
        .await?;
    audit::record(
        &staff,
        "role.revoked",
        ("user", user_id),
        json!({ "role": role.slug }),
        Some(&request),
    )
    .await?;

    Ok(Redirect::back().with("status", format!("Removed from {}.", role.name)))
}
