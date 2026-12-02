use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("handle").length(30).unique();
            table.string("bio").length(160).nullable();
        })
        .await?;

    // Handles are stored lowercase, so one plain unique index is enough to stop @Haru and @haru coexisting...
    tx.query("ALTER TABLE users ADD CONSTRAINT users_handle_format CHECK (handle ~ '^[a-z0-9_.]{3,30}$')")
        .statement()
        .await?;

    tx.query("CREATE UNIQUE INDEX users_email_lower_unique ON users (lower(email))")
        .statement()
        .await?;

    Ok(())
}
