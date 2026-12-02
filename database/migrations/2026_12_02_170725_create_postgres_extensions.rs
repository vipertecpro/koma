use laravel::db::AnyTransaction;

/// Extensions later migrations rely on. All three are "trusted" since PostgreSQL 13, so the
/// database's owner can create them without being a superuser, as in CI or a fresh install.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query("CREATE EXTENSION IF NOT EXISTS pg_trgm").statement().await?;
    tx.query("CREATE EXTENSION IF NOT EXISTS citext").statement().await?;
    tx.query("CREATE EXTENSION IF NOT EXISTS unaccent").statement().await?;

    Ok(())
}
