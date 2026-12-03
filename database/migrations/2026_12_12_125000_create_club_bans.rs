use laravel::db::AnyTransaction;

/// Club bans (track C): a fan a moderator removed can't join again, or ask to, for 30 days. The
/// row is written in the same transaction as the removal, and `clubs::join` and `clubs::ask`
/// check it in the statement that would let them back in.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("club_bans", |table| {
            table.foreign_id("club_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("banned_by").nullable().references("users").null_on_delete();
            table.timestamp("created_at").use_current();

            table.primary(["club_id", "user_id"]);
        })
        .await?;

    tx.query("CREATE INDEX club_bans_user_index ON club_bans (user_id)")
        .statement()
        .await?;

    Ok(())
}
