//! Bulk loading the way Postgres likes it.
//!
//! Every row `COPY` writes into an indexed table also inserts into each index at a random spot,
//! and every foreign key looks the parent row up. For millions of rows it's far faster to drop
//! the indexes and keys, stream the rows in, then build each index once from sorted data and check
//! each key in a single pass. The definitions come from the Postgres catalog, so they always match
//! what the migrations created.

use std::future::Future;

use laravel::db::sqlx::{self, AssertSqlSafe, Postgres, Row};
use laravel::db::{self};

/// What [`without_indexes`] leaves in place on a table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keep {
    /// Keep the primary key, for a table other tables' foreign keys point at.
    PrimaryKey,
    /// Drop everything, primary key included.
    Nothing,
}

/// Drops the indexes and keys of each table, runs `load`, then puts them all back, even when
/// `load` fails. Check constraints and `NOT NULL` stay in place throughout.
pub async fn without_indexes<T>(
    tables: &[(&str, Keep)],
    load: impl Future<Output = laravel::Result<T>>,
) -> laravel::Result<T> {
    let mut restore = Vec::new();
    for (table, keep) in tables {
        restore.push(drop_indexes(table, *keep).await?);
    }

    let loaded = load.await;
    for statements in restore.into_iter().rev() {
        rebuild(statements).await?;
    }

    loaded
}

/// Drops the table's foreign keys, plain indexes and unique keys (and its primary key unless
/// kept). Returns the statements that recreate them, in the order to run them.
async fn drop_indexes(table: &str, keep: Keep) -> laravel::Result<Vec<String>> {
    let mut native = db::default_connection_for::<Postgres>()?.acquire().await?;

    let constraints = sqlx::query(
        "SELECT conname::text, contype::text, pg_get_constraintdef(oid) FROM pg_constraint \
         WHERE conrelid = $1::regclass AND contype IN ('p', 'u', 'f') \
         ORDER BY CASE contype WHEN 'p' THEN 0 WHEN 'u' THEN 1 ELSE 2 END, conname",
    )
    .bind(table)
    .fetch_all(&mut *native)
    .await?;
    let indexes = sqlx::query(
        "SELECT index.relname::text, pg_get_indexdef(index.oid) FROM pg_index \
         JOIN pg_class index ON index.oid = pg_index.indexrelid \
         WHERE pg_index.indrelid = $1::regclass AND NOT EXISTS ( \
             SELECT 1 FROM pg_constraint WHERE conindid = pg_index.indexrelid AND conrelid = pg_index.indrelid) \
         ORDER BY index.relname",
    )
    .bind(table)
    .fetch_all(&mut *native)
    .await?;

    let mut keys = Vec::new();
    let mut foreign = Vec::new();
    for row in &constraints {
        let (name, kind, definition): (String, String, String) = (row.try_get(0)?, row.try_get(1)?, row.try_get(2)?);
        if kind == "p" && keep == Keep::PrimaryKey {
            continue;
        }
        let add = format!("ALTER TABLE {table} ADD CONSTRAINT \"{name}\" {definition}");
        if kind == "f" {
            foreign.push((name, add))
        } else {
            keys.push((name, add))
        }
    }

    for (name, _) in &foreign {
        execute(&mut native, format!("ALTER TABLE {table} DROP CONSTRAINT \"{name}\"")).await?;
    }
    for row in &indexes {
        let name: String = row.try_get(0)?;
        execute(&mut native, format!("DROP INDEX \"{name}\"")).await?;
    }
    for (name, _) in &keys {
        execute(&mut native, format!("ALTER TABLE {table} DROP CONSTRAINT \"{name}\"")).await?;
    }

    let mut statements: Vec<String> = keys.into_iter().map(|(_, add)| add).collect();
    for row in &indexes {
        statements.push(row.try_get(1)?);
    }
    statements.extend(foreign.into_iter().map(|(_, add)| add));

    Ok(statements)
}

/// Runs the recreate statements on one connection with enough memory to sort in RAM. If one
/// fails, the error lists every statement still to run, so nothing is lost.
async fn rebuild(statements: Vec<String>) -> laravel::Result<()> {
    let mut native = db::default_connection_for::<Postgres>()?.acquire().await?;
    execute(&mut native, "SET maintenance_work_mem = '1GB'".to_owned()).await?;

    for (done, statement) in statements.iter().enumerate() {
        if let Err(error) = execute(&mut native, statement.clone()).await {
            return Err(laravel::Error::msg(format!(
                "Rebuilding indexes failed ({error}). Run these statements as the owner role to finish:\n{}",
                statements[done..].join(";\n")
            )));
        }
    }

    Ok(())
}

async fn execute(native: &mut sqlx::pool::PoolConnection<Postgres>, sql: String) -> Result<(), sqlx::Error> {
    sqlx::query(AssertSqlSafe(sql)).execute(&mut **native).await.map(|_| ())
}
