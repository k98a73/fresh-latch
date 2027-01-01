use laravel::db;
use laravel::http::NoContent;
use laravel::prelude::*;
use laravel::validation::{InvalidInput, ValidRequest};

use crate::models::Product;

#[laravel::input]
#[validate(anyone)]
pub struct StockAddition {
    #[validate(min_value(1))]
    pub quantity: i32,
}

/// An `Idempotency-Key` never expires. A retry with the same key and quantity returns 204 without adding the stock again.
pub async fn store(Params(product_id): Params<i64>, input: ValidRequest<StockAddition>) -> laravel::Result<NoContent> {
    let product_id = u64::try_from(product_id).map_err(|_| laravel::abort_with(404, "Product not found."))?;
    let quantity = input.quantity;

    let key = match input.request().header("idempotency-key") {
        None => None,
        Some(key) if (1..=255).contains(&key.len()) => Some(key.to_owned()),
        Some(_) => {
            let mut errors = InvalidInput::new();
            errors.add(
                "Idempotency-Key",
                "The Idempotency-Key header must be 1 to 255 characters.",
            );
            return Err(errors.into());
        }
    };

    db::transaction(async |_| {
        let product = Product::query().filter(Product::id.eq(product_id));
        // Lock first so the next statement sees the holds of checkouts it waited for...
        if product.clone().lock_for_update().first().await?.is_none() {
            laravel::abort!(404, "Product not found.");
        }

        if let Some(key) = &key {
            // The product lock above serializes retries of the same key, so this check cannot race.
            let recorded = db::query!(
                "SELECT quantity FROM stock_addition_keys \
                 WHERE product_id = {product_id} AND idempotency_key = {key}"
            )
            .scalar::<i32>()
            .await?;

            match recorded {
                // The first request already added this stock, so the retry changes nothing.
                Some(recorded_quantity) if recorded_quantity == quantity => return Ok(NoContent),
                Some(_) => laravel::abort!(422, "The Idempotency-Key was already used for a different request."),
                None => {}
            }
        }

        let limit = i32::MAX - quantity;
        let updated = product
            .filter(db::raw!(
                "stock <= {limit} - (SELECT COALESCE(SUM(order_items.quantity), 0) FROM order_items \
                 JOIN orders ON orders.id = order_items.order_id \
                 WHERE order_items.product_id = products.id AND orders.status = 'pending')"
            ))
            .increment(Product::stock, quantity)
            .await?;

        if updated == 0 {
            laravel::abort!(409, "Stock exceeds the maximum quantity.");
        }

        if let Some(key) = &key {
            db::query!(
                "INSERT INTO stock_addition_keys (product_id, idempotency_key, quantity, created_at) \
                 VALUES ({product_id}, {key}, {quantity}, clock_timestamp())"
            )
            .statement()
            .await?;
        }

        Ok(NoContent)
    })
    .await
}

#[laravel::input]
#[validate(anyone)]
pub struct StockReduction {
    #[validate(min_value(1))]
    pub quantity: i32,
}

/// Reduces the sellable stock. Held and confirmed quantities are not part of the sellable stock, so they are never touched.
pub async fn reduce(
    Params(product_id): Params<i64>,
    input: ValidRequest<StockReduction>,
) -> laravel::Result<NoContent> {
    let product_id = u64::try_from(product_id).map_err(|_| laravel::abort_with(404, "Product not found."))?;
    let quantity = input.quantity;

    db::transaction(async |_| {
        let product = Product::query().filter(Product::id.eq(product_id));
        if product.clone().lock_for_update().first().await?.is_none() {
            laravel::abort!(404, "Product not found.");
        }

        // The stock never goes below zero, so the reduction cannot take units that are held or confirmed.
        let updated = product
            .filter(Product::stock.ge(quantity))
            .decrement(Product::stock, quantity)
            .await?;

        if updated == 0 {
            laravel::abort!(409, "Sellable stock is less than the quantity to reduce.");
        }

        Ok(NoContent)
    })
    .await
}
