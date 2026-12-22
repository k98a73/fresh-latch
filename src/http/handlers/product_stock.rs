use laravel::db;
use laravel::http::NoContent;
use laravel::prelude::*;

use crate::models::Product;

#[laravel::input]
#[validate(anyone)]
pub struct StockAddition {
    #[validate(min_value(1))]
    pub quantity: i32,
}

pub async fn store(Params(product_id): Params<i64>, Valid(input): Valid<StockAddition>) -> laravel::Result<NoContent> {
    let product_id = u64::try_from(product_id).map_err(|_| laravel::abort_with(404, "Product not found."))?;
    db::transaction(async |_| {
        let product = Product::query().filter(Product::id.eq(product_id));
        // Lock first so the next statement sees the holds of checkouts it waited for...
        if product.clone().lock_for_update().first().await?.is_none() {
            laravel::abort!(404, "Product not found.");
        }

        // Held units come back on release, so they count toward the limit...
        let limit = i32::MAX - input.quantity;
        let updated = product
            .filter(db::raw!(
                "stock <= {limit} - (SELECT COALESCE(SUM(order_items.quantity), 0) FROM order_items \
                 JOIN orders ON orders.id = order_items.order_id \
                 WHERE order_items.product_id = products.id AND orders.status = 'pending')"
            ))
            .increment(Product::stock, input.quantity)
            .await?;

        if updated == 0 {
            laravel::abort!(409, "Stock exceeds the maximum quantity.");
        }

        Ok(NoContent)
    })
    .await
}
