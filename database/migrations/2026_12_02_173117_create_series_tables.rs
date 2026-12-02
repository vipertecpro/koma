use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("series", |table| {
            table.id();
            table.string("slug").length(120).unique();
            table.string("title").length(160);
            table.string("title_native").length(160).nullable();
            table.text("synopsis").nullable();
            table.string("format").length(10).default("tv");
            table.string("status").length(10).default("finished");
            table.string("season").length(10).nullable();
            table.integer("year").nullable();
            table.string("studio").length(80).nullable();
            table.jsonb("genres").default("[]");
            table.integer("episodes_count").default(0);
            table.integer("spoiler_window_days").default(30);
            table.big_integer("watchers_count").default(0);
            table.timestamps();

            table.index(["year", "season"]);
        })
        .await?;

    tx.query("CREATE INDEX series_popular_index ON series (watchers_count DESC, id)")
        .statement()
        .await?;
    tx.query("CREATE INDEX series_title_trgm_index ON series USING gin (lower(title) gin_trgm_ops)")
        .statement()
        .await?;
    tx.query("CREATE INDEX series_genres_index ON series USING gin (genres)")
        .statement()
        .await?;

    tx.schema()
        .create("episodes", |table| {
            table.id();
            table.foreign_id("series_id").constrained().cascade_on_delete();
            table.integer("number");
            table.string("title").length(160);
            table.timestamp("aired_at").nullable();
            table.integer("duration_minutes").default(24);
            table.timestamps();

            table.unique(["series_id", "number"]);
            table.index("aired_at");
        })
        .await?;

    Ok(())
}
