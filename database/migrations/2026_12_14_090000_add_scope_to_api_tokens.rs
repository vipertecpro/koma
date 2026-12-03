use laravel::db::AnyTransaction;

/// A token is either `full` or `setup`. An account that hasn't verified its email and finished the
/// welcome steps only ever gets a `setup` token: it opens the verify and welcome endpoints and
/// nothing else, and it ends a day after it was issued. Finishing setup trades it for a `full` one
/// (see `actions::tokens`). Every token issued before this is `full`.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.query(
        "ALTER TABLE api_tokens ADD COLUMN scope text NOT NULL DEFAULT 'full' \
         CONSTRAINT api_tokens_scope_check CHECK (scope IN ('full', 'setup'))",
    )
    .statement()
    .await?;

    Ok(())
}
