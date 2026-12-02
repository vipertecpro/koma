use laravel::model::model;
use laravel::time::Timestamp;

#[model]
pub struct Role {
    pub id: i64,
    pub slug: String,
    pub name: String,
    pub description: String,
    pub is_system: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

use laravel::auth::{Access, policy};

use crate::models::User;
use crate::support::permission::{self, Permission};

/// What staff may do in The Desk. Abilities answer 404 rather than 403 for The Desk itself, so
/// its existence isn't confirmed to anyone without access.
pub struct DeskPolicy;

#[policy]
impl DeskPolicy {
    pub async fn view(user: &User) -> laravel::Result<Access> {
        Ok(match permission::of(user.id).await?.contains(&Permission::DeskView) {
            true => Access::allow(),
            false => Access::deny_as_not_found(),
        })
    }

    pub async fn view_people(user: &User) -> laravel::Result<Access> {
        DeskPolicy::holds(user, Permission::PeopleView).await
    }

    pub async fn moderate_people(user: &User) -> laravel::Result<Access> {
        DeskPolicy::holds(user, Permission::PeopleModerate).await
    }

    pub async fn verify_people(user: &User) -> laravel::Result<Access> {
        DeskPolicy::holds(user, Permission::PeopleVerify).await
    }

    pub async fn manage_roles(user: &User) -> laravel::Result<Access> {
        DeskPolicy::holds(user, Permission::RolesManage).await
    }

    pub async fn view_audit(user: &User) -> laravel::Result<Access> {
        DeskPolicy::holds(user, Permission::AuditView).await
    }

    pub async fn edit_catalogue(user: &User) -> laravel::Result<Access> {
        DeskPolicy::holds(user, Permission::CatalogueEdit).await
    }
}

impl DeskPolicy {
    async fn holds(user: &User, needed: Permission) -> laravel::Result<Access> {
        Ok(match permission::of(user.id).await?.contains(&needed) {
            true => Access::allow(),
            false => Access::deny(format!("Your role doesn't include \"{}\".", needed.label())),
        })
    }
}
