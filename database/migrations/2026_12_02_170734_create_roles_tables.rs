use laravel::db::AnyTransaction;

/// The roles every Koma install starts with, and the permissions each one holds today. Later
/// milestones grant new permissions in migrations of their own, so this snapshot never changes...
const ROLES: &[(&str, &str, &str)] = &[
    ("owner", "Owner", "Everything, including who else gets which role."),
    ("admin", "Admin", "Runs the platform day to day. Can't change roles."),
    ("moderator", "Moderator", "Works the proof desk and acts on reported people and content."),
    ("support", "Support", "Looks people up and helps them, without moderation powers."),
    ("catalogue", "Catalogue editor", "Keeps the series and episode catalogue accurate."),
    ("analyst", "Analyst", "Reads analytics and the audit log. Changes nothing."),
];

const GRANTS: &[(&str, &[&str])] = &[
    ("owner", &["desk.view", "people.view", "people.moderate", "people.verify", "roles.manage", "audit.view"]),
    ("admin", &["desk.view", "people.view", "people.moderate", "people.verify", "audit.view"]),
    ("moderator", &["desk.view", "people.view", "people.moderate"]),
    ("support", &["desk.view", "people.view"]),
    ("catalogue", &["desk.view"]),
    ("analyst", &["desk.view", "audit.view"]),
];

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("roles", |table| {
            table.id();
            table.string("slug").length(40).unique();
            table.string("name").length(60);
            table.string("description").length(200);
            table.boolean("is_system").default(false);
            table.timestamps();
        })
        .await?;

    tx.schema()
        .create("role_permissions", |table| {
            table.foreign_id("role_id").constrained().cascade_on_delete();
            table.string("permission").length(60);

            table.primary(["role_id", "permission"]);
        })
        .await?;

    tx.schema()
        .create("role_user", |table| {
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("role_id").constrained().cascade_on_delete();
            table.foreign_id("granted_by").nullable().references("users").null_on_delete();
            table.timestamp("created_at").use_current();

            table.primary(["user_id", "role_id"]);
            table.index("role_id");
        })
        .await?;

    for (slug, name, description) in ROLES {
        tx.query(
            "INSERT INTO roles (slug, name, description, is_system, created_at, updated_at) \
             VALUES ($1, $2, $3, true, now(), now())",
        )
        .bind(*slug)
        .bind(*name)
        .bind(*description)
        .statement()
        .await?;
    }

    for (slug, permissions) in GRANTS {
        for permission in *permissions {
            tx.query(
                "INSERT INTO role_permissions (role_id, permission) \
                 SELECT id, $2 FROM roles WHERE slug = $1",
            )
            .bind(*slug)
            .bind(*permission)
            .statement()
            .await?;
        }
    }

    Ok(())
}
