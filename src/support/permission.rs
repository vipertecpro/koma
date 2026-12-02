use std::collections::BTreeSet;

use laravel::db;
use serde::Serialize;

/// Everything a staff member may be allowed to do in The Desk. Roles grant these by name in
/// the `role_permissions` table; the names here are the whole vocabulary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(into = "&'static str")]
pub enum Permission {
    DeskView,
    PeopleView,
    PeopleModerate,
    PeopleVerify,
    RolesManage,
    AuditView,
    CatalogueEdit,
}

impl Permission {
    pub const ALL: [Permission; 7] = [
        Permission::DeskView,
        Permission::PeopleView,
        Permission::PeopleModerate,
        Permission::PeopleVerify,
        Permission::RolesManage,
        Permission::AuditView,
        Permission::CatalogueEdit,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Permission::DeskView => "desk.view",
            Permission::PeopleView => "people.view",
            Permission::PeopleModerate => "people.moderate",
            Permission::PeopleVerify => "people.verify",
            Permission::RolesManage => "roles.manage",
            Permission::AuditView => "audit.view",
            Permission::CatalogueEdit => "catalogue.edit",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Permission::DeskView => "Open The Desk",
            Permission::PeopleView => "Look people up",
            Permission::PeopleModerate => "Suspend, ban and sign people out",
            Permission::PeopleVerify => "Give and remove verified badges",
            Permission::RolesManage => "Change roles and who holds them",
            Permission::AuditView => "Read the audit log",
            Permission::CatalogueEdit => "Edit the series catalogue",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|permission| permission.name() == name)
    }
}

impl From<Permission> for &'static str {
    fn from(permission: Permission) -> Self {
        permission.name()
    }
}

/// The permissions a user holds through all of their roles. Empty for everyone who isn't staff.
pub async fn of(user_id: i64) -> laravel::Result<BTreeSet<Permission>> {
    let rows = db::query!(
        "SELECT DISTINCT rp.permission FROM role_user ru \
         JOIN role_permissions rp ON rp.role_id = ru.role_id \
         WHERE ru.user_id = {user_id}"
    )
    .select()
    .await?;

    let mut permissions = BTreeSet::new();

    for row in rows {
        let name: String = row.try_get(0)?;

        if let Some(permission) = Permission::from_name(&name) {
            permissions.insert(permission);
        }
    }

    Ok(permissions)
}
