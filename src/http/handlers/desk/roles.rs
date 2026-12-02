use std::collections::BTreeSet;

use laravel::auth::Authenticated;
use laravel::db;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::validation::ValidRequest;
use serde::Serialize;
use serde_json::json;

use crate::actions::audit;
use crate::models::{DeskPolicy, Role, User};
use crate::support::permission::{self, Permission};

#[derive(Serialize)]
struct RoleView {
    id: i64,
    slug: String,
    name: String,
    description: String,
    permissions: Vec<Permission>,
    members: Vec<Member>,
    member_count: i64,
}

#[derive(Serialize)]
struct Member {
    id: i64,
    name: String,
    handle: String,
}

#[derive(Serialize)]
struct PermissionView {
    name: &'static str,
    label: &'static str,
}

pub async fn index(Authenticated(user): Authenticated<User>) -> laravel::Result<Page> {
    let roles = Role::query().order_by(Role::id.asc()).get().await?;
    let mut views = Vec::new();

    for role in roles {
        views.push(view(role).await?);
    }

    let catalogue: Vec<PermissionView> = Permission::ALL
        .iter()
        .map(|permission| PermissionView {
            name: permission.name(),
            label: permission.label(),
        })
        .collect();
    let can_manage = permission::of(user.id).await?.contains(&Permission::RolesManage);

    Ok(inertia::render(
        "desk/Roles",
        props! { roles => views, catalogue, can_manage },
    ))
}

#[laravel::input]
#[validate(authenticated)]
pub struct Grants {
    #[serde(default)]
    permissions: Vec<String>,
}

/// Replaces a role's permissions. The owner role always keeps everything, so nobody can lock
/// the platform out of its own Desk.
pub async fn update(
    Authenticated(staff): Authenticated<User>,
    role: Role,
    request: ValidRequest<Grants>,
) -> laravel::Result<Redirect> {
    staff.authorize(DeskPolicy::edit_role, &role).await?;

    if role.slug == "owner" {
        return Ok(Redirect::back().with("status", "The owner role always has every permission."));
    }

    let chosen: BTreeSet<Permission> = request
        .permissions
        .iter()
        .filter_map(|name| Permission::from_name(name))
        .collect();
    let role_id = role.id;

    db::transaction(async |_| {
        db::query!("DELETE FROM role_permissions WHERE role_id = {role_id}")
            .delete()
            .await?;

        for permission in &chosen {
            let name = permission.name();
            db::query!("INSERT INTO role_permissions (role_id, permission) VALUES ({role_id}, {name})")
                .insert()
                .await?;
        }

        Ok(())
    })
    .await?;

    let names: Vec<&str> = chosen.iter().map(|permission| permission.name()).collect();
    audit::record(
        &staff,
        "role.updated",
        ("role", role.id),
        json!({ "permissions": names }),
        Some(request.request()),
    )
    .await?;

    Ok(Redirect::back().with("status", format!("{} saved.", role.name)))
}

async fn view(role: Role) -> laravel::Result<RoleView> {
    let role_id = role.id;
    let permissions: Vec<Permission> =
        db::query!("SELECT permission FROM role_permissions WHERE role_id = {role_id} ORDER BY permission")
            .select()
            .await?
            .iter()
            .filter_map(|row| row.try_get::<String>(0).ok())
            .filter_map(|name| Permission::from_name(&name))
            .collect();
    let members: Vec<Member> = db::query!(
        "SELECT users.id, users.name, users.handle FROM users JOIN role_user ON role_user.user_id = users.id \
         WHERE role_user.role_id = {role_id} ORDER BY role_user.created_at LIMIT 12"
    )
    .select()
    .await?
    .iter()
    .map(|row| {
        Ok(Member {
            id: row.try_get(0)?,
            name: row.try_get(1)?,
            handle: row.try_get(2)?,
        })
    })
    .collect::<laravel::Result<_>>()?;
    let member_count = db::query!("SELECT count(*) FROM role_user WHERE role_id = {role_id}")
        .scalar::<i64>()
        .await?
        .unwrap_or(0);

    Ok(RoleView {
        id: role.id,
        slug: role.slug,
        name: role.name,
        description: role.description,
        permissions,
        members,
        member_count,
    })
}
