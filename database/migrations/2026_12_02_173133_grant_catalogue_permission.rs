use laravel::db::AnyTransaction;

/// Milestone 2's new permission, granted to the roles that should hold it.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query(
        "INSERT INTO role_permissions (role_id, permission) \
         SELECT id, 'catalogue.edit' FROM roles WHERE slug IN ('owner', 'admin', 'catalogue') \
         ON CONFLICT DO NOTHING",
    )
    .statement()
    .await?;

    Ok(())
}
