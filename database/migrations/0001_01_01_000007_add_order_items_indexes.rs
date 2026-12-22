use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("order_items", |table| {
            table.index(["order_id"]);
            table.index(["product_id"]);
        })
        .await
}
