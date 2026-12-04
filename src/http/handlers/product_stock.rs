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
    let product = Product::query().filter(Product::id.eq(product_id));
    let updated = product
        .filter(Product::stock.le(i32::MAX - input.quantity))
        .increment(Product::stock, input.quantity)
        .await?;

    if updated == 0 {
        if Product::find(product_id).await?.is_none() {
            laravel::abort!(404, "Product not found.");
        }
        laravel::abort!(409, "Stock exceeds the maximum quantity.");
    }

    Ok(NoContent)
}
