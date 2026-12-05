use laravel::db::{AnyTransaction, col};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("products", |table| {
            table.id();
            table.string("name");
            table.integer("price");
            table.integer("stock").default(0);
            table.integer("per_order_limit");
            table.boolean("on_sale");

            table.check("products_price_check", col("price").ge(0));
            table.check("products_stock_check", col("stock").ge(0));
            table.check("products_per_order_limit_check", col("per_order_limit").ge(1));
        })
        .await
}
