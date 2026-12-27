use laravel::db::{Transaction, col};

/// Remembers the `Idempotency-Key` of each stock addition, so a retried request adds the stock once.
/// `created_at` is set from the database clock and read back as `timestamptz`, like `orders.expires_at`.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("stock_addition_keys", |table| {
            table.id();
            table.foreign_id("product_id").constrained();
            table.string("idempotency_key");
            table.integer("quantity");
            table.timestamp("created_at");

            table.unique(["product_id", "idempotency_key"]);
            table.check("stock_addition_keys_quantity_check", col("quantity").ge(1));
        })
        .await?;

    tx.query("ALTER TABLE stock_addition_keys ALTER COLUMN created_at TYPE timestamptz USING created_at AT TIME ZONE 'UTC'")
        .statement()
        .await?;

    Ok(())
}
