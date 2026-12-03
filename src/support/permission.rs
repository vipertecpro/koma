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
    ContentModerate,
    // track D: messages
    ConversationsView,
    MessagesReadReported,
}

impl Permission {
    pub const ALL: [Permission; 10] = [
        Permission::DeskView,
        Permission::PeopleView,
        Permission::PeopleModerate,
        Permission::PeopleVerify,
        Permission::RolesManage,
        Permission::AuditView,
        Permission::CatalogueEdit,
        Permission::ContentModerate,
        // track D: messages
        Permission::ConversationsView,
        Permission::MessagesReadReported,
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
            Permission::ContentModerate => "content.moderate",
            // track D: messages
            Permission::ConversationsView => "conversations.view",
            Permission::MessagesReadReported => "messages.read_reported",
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
            Permission::ContentModerate => "Remove and restore posts",
            // track D: messages
            Permission::ConversationsView => "See who talks to whom, never what they say",
            Permission::MessagesReadReported => "Read messages someone reported",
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

/// The most senior rank, held through the owner role.
pub const OWNER: u8 = 4;

/// How senior a role is. Staff act only on people ranked below them, so a moderator can't ban an
/// admin and an admin can't take an owner's role away.
pub fn role_rank(slug: &str) -> u8 {
    match slug {
        "owner" => OWNER,
        "admin" => 3,
        "moderator" => 2,
        _ => 1,
    }
}

/// A person's rank: their most senior role's, or 0 for someone who isn't staff.
pub async fn rank(user_id: i64) -> laravel::Result<u8> {
    let rows =
        db::query!("SELECT r.slug FROM role_user ru JOIN roles r ON r.id = ru.role_id WHERE ru.user_id = {user_id}")
            .select()
            .await?;

    let mut rank = 0;

    for row in rows {
        let slug: String = row.try_get(0)?;
        rank = rank.max(role_rank(&slug));
    }

    Ok(rank)
}
