use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("order_items", |table| {
            table.id();
            table.foreign_id("order_id").constrained();
            table.foreign_id("product_id").constrained();
            table.integer("quantity");
            table.integer("unit_price");

            table.check("order_items_quantity_check", col("quantity").ge(1));
            table.check("order_items_unit_price_check", col("unit_price").ge(0));
        })
        .await
}
