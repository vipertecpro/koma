use laravel::db::AnyTransaction;

/// What ties a fan to a story beyond a watchlist: the one character they hold dearest (their
/// 推し, oshi), the birthdays fans celebrate, and the real places a story is set in, which fans
/// visit and stamp like a pilgrim's book.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("characters", |table| {
            table.small_integer("birth_month").nullable();
            table.small_integer("birth_day").nullable();
            table.integer("oshi_count").default(0);
        })
        .await?;
    tx.query(
        "ALTER TABLE characters ADD CONSTRAINT characters_birthday_valid \
         CHECK (birth_month BETWEEN 1 AND 12 AND birth_day BETWEEN 1 AND 31)",
    )
    .statement()
    .await?;
    tx.query(
        "CREATE INDEX characters_birthday_index ON characters (birth_month, birth_day, oshi_count DESC) \
         WHERE birth_month IS NOT NULL",
    )
    .statement()
    .await?;

    tx.schema()
        .alter("users", |table| {
            table.foreign_id("oshi_id").nullable().references("characters").null_on_delete();
            table.timestamp("oshi_since").nullable();
        })
        .await?;
    tx.query("CREATE INDEX users_oshi_index ON users (oshi_id) WHERE oshi_id IS NOT NULL")
        .statement()
        .await?;

    tx.schema()
        .create("birthday_wishes", |table| {
            table.foreign_id("character_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.small_integer("year");
            table.timestamp("created_at");

            table.primary(["character_id", "year", "user_id"]);
            table.index(["user_id", "year"]);
        })
        .await?;

    // The count shown on a birthday, kept beside the wishes so a popular birthday reads one row
    // instead of counting a million.
    tx.schema()
        .create("birthday_wish_counts", |table| {
            table.foreign_id("character_id").constrained().cascade_on_delete();
            table.small_integer("year");
            table.integer("wishes").default(0);

            table.primary(["character_id", "year"]);
        })
        .await?;

    tx.schema()
        .create("places", |table| {
            table.id();
            table.string("wikidata_id").length(16).nullable().unique();
            table.string("name").length(200);
            table.string("name_native").length(200).nullable();
            table.double("latitude");
            table.double("longitude");
            table.integer("stamps_count").default(0);
        })
        .await?;
    tx.query(
        "ALTER TABLE places ADD CONSTRAINT places_on_earth \
         CHECK (latitude BETWEEN -90 AND 90 AND longitude BETWEEN -180 AND 180)",
    )
    .statement()
    .await?;

    tx.schema()
        .create("place_series", |table| {
            table.foreign_id("series_id").constrained().cascade_on_delete();
            table.foreign_id("place_id").constrained().cascade_on_delete();
            table.small_integer("position").default(0);

            table.primary(["series_id", "place_id"]);
            table.index(["place_id", "series_id"]);
        })
        .await?;

    // A stamp records that a fan says they stood there, and when. Never where they were.
    tx.schema()
        .create("place_stamps", |table| {
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.foreign_id("place_id").constrained().cascade_on_delete();
            // The day only: a stamp at a place with known coordinates and an exact time would be
            // a record of where a fan was, to the second.
            table.date("stamped_on");

            table.primary(["user_id", "place_id"]);
            table.index(["place_id"]);
        })
        .await?;

    Ok(())
}
