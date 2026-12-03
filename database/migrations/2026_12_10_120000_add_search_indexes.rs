use laravel::db::AnyTransaction;

/// Track A: search (docs/15).
///
/// Expression indexes rather than new columns, so nothing that writes these tables changes. A
/// query uses an index only when it repeats the expression exactly, so `src/actions/search.rs`
/// spells each one out once, in a macro, and a test checks the plans.
///
/// - Series: every title in one lowercase string for trigrams (substrings, Japanese, typos), and
///   English and romaji titles plus the synopsis as words for full text ("dragons" finds
///   "dragon").
/// - Characters: the name and the native name, for trigrams.
/// - Hashtags: the name, for trigrams.
///
/// Fans already have trigram indexes on `lower(name)` and `handle` (accounts migration).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    for statement in [
        "CREATE INDEX series_search_text_index ON series USING gin \
         ((lower(title || ' ' || coalesce(title_romaji, '') || ' ' || coalesce(title_native, ''))) gin_trgm_ops)",
        "CREATE INDEX series_search_words_index ON series USING gin \
         ((setweight(to_tsvector('english', title), 'A') \
           || setweight(to_tsvector('simple', coalesce(title_romaji, '')), 'A') \
           || setweight(to_tsvector('english', coalesce(synopsis, '')), 'C')))",
        "CREATE INDEX characters_search_text_index ON characters USING gin \
         ((lower(name || ' ' || coalesce(name_native, ''))) gin_trgm_ops)",
        "CREATE INDEX hashtags_name_trgm_index ON hashtags USING gin (name gin_trgm_ops)",
    ] {
        tx.query(statement).statement().await?;
    }

    Ok(())
}
