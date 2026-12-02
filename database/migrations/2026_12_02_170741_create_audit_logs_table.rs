use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("audit_logs", |table| {
            table.id();
            table.foreign_id("actor_id").nullable().references("users").null_on_delete();
            table.string("action").length(80);
            table.string("subject_type").length(40).nullable();
            table.big_integer("subject_id").nullable();
            table.jsonb("details").default("{}");
            table.string("ip_address").length(45).nullable();
            table.string("user_agent").length(300).nullable();
            table.timestamp("created_at").use_current();

            table.index(["subject_type", "subject_id"]);
            table.index(["actor_id", "created_at"]);
            table.index("created_at");
        })
        .await?;

    // Append-only: the running app may add entries but never change or remove them...
    tx.query(
        "DO $$ BEGIN \
           IF EXISTS (SELECT FROM pg_roles WHERE rolname = 'koma_app') THEN \
             REVOKE UPDATE, DELETE, TRUNCATE ON audit_logs FROM koma_app; \
           END IF; \
         END $$",
    )
    .statement()
    .await?;

    Ok(())
}
