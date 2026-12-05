use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("orders", |table| {
            table.id();
            table.string("email");
            table.string("status");
            table.timestamp("expires_at");

            table.check(
                "orders_status_check",
                col("status").is_in(["pending", "confirmed", "failed", "expired"]),
            );
        })
        .await
}
