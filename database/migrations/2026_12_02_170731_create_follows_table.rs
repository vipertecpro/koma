use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("follows", |table| {
            table.foreign_id("follower_id").references("users").cascade_on_delete();
            table.foreign_id("followee_id").references("users").cascade_on_delete();
            table.timestamp("created_at").use_current();

            table.primary(["follower_id", "followee_id"]);
            table.index(["followee_id", "created_at"]);
        })
        .await?;

    tx.query("ALTER TABLE follows ADD CONSTRAINT follows_not_self CHECK (follower_id <> followee_id)")
        .statement()
        .await?;

    Ok(())
}
