use laravel::db::Transaction;

/// Without a time zone, PostgreSQL reads and writes the column in the session's `TimeZone`, so a
/// session outside UTC shifts Hold deadlines. The stored values are UTC. The schema builder has no
/// `timestamptz` column type.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("ALTER TABLE orders ALTER COLUMN expires_at TYPE timestamptz USING expires_at AT TIME ZONE 'UTC'")
        .statement()
        .await?;

    Ok(())
}
