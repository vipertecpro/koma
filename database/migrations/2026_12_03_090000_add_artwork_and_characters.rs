use laravel::db::AnyTransaction;

/// The real catalogue's extra fields, and characters. Everything here comes from openly licensed
/// sources (see docs/data-sources.md); artwork is only ever a URL, never a stored copy.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("series", |table| {
            table.string("title_romaji").length(200).nullable();
            table.integer("mal_id").nullable().unique();
            table.string("wikidata_id").length(16).nullable();
            table.text("cover_url").nullable();
            table.string("theme_colour").length(7).nullable();
            table.double("score").nullable();
            table.jsonb("tags").default("[]");
            table.text("synopsis_url").nullable();
        })
        .await?;
    tx.query("ALTER TABLE series ALTER COLUMN title TYPE varchar(200), ALTER COLUMN title_native TYPE varchar(200)")
        .statement()
        .await?;

    tx.schema()
        .create("characters", |table| {
            table.id();
            table.string("slug").length(140).unique();
            table.string("wikidata_id").length(16).nullable().unique();
            table.string("name").length(160);
            table.string("name_native").length(160).nullable();
            table.string("summary").length(255).nullable();
            table.text("biography").nullable();
            table.text("biography_url").nullable();
            table.string("gender").length(40).nullable();
            table.string("kind").length(80).nullable();
            table.string("affiliation").length(160).nullable();
            table.jsonb("voices").default("[]");
            table.text("image_url").nullable();
            table.integer("series_count").default(0);
            table.timestamps();
        })
        .await?;
    tx.query("CREATE INDEX characters_name_trgm_index ON characters USING gin (lower(name) gin_trgm_ops)")
        .statement()
        .await?;

    tx.schema()
        .create("character_series", |table| {
            table.foreign_id("series_id").constrained().cascade_on_delete();
            table.foreign_id("character_id").constrained().cascade_on_delete();
            table.small_integer("position").default(0);

            table.primary(["series_id", "character_id"]);
            table.index(["character_id", "series_id"]);
        })
        .await?;

    Ok(())
}
