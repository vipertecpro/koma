use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("watchlist_entries", |table| {
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("series_id").references("series").cascade_on_delete();
            table.string("status").length(12);
            table.integer("progress").default(0);
            table.small_integer("score").nullable();
            table.timestamps();

            table.primary(["user_id", "series_id"]);
            table.index(["series_id", "status"]);
            table.index(["user_id", "updated_at"]);
        })
        .await?;

    tx.query(
        "ALTER TABLE watchlist_entries ADD CONSTRAINT watchlist_status_known \
         CHECK (status IN ('watching', 'completed', 'planned', 'paused', 'dropped'))",
    )
    .statement()
    .await?;
    tx.query("ALTER TABLE watchlist_entries ADD CONSTRAINT watchlist_score_range CHECK (score BETWEEN 1 AND 10)")
        .statement()
        .await?;
    tx.query("ALTER TABLE watchlist_entries ADD CONSTRAINT watchlist_progress_positive CHECK (progress >= 0)")
        .statement()
        .await?;

    Ok(())
}
