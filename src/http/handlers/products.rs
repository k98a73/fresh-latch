use laravel::prelude::*;
use serde::Serialize;

use crate::models::Product;

#[derive(Serialize)]
pub struct ListedProduct {
    id: u64,
    name: String,
    price: i32,
    per_order_limit: i32,
    available_quantity: i32,
}

pub async fn index() -> laravel::Result<Json<Vec<ListedProduct>>> {
    let products = Product::query()
        .filter(Product::on_sale.eq(true))
        .order_by(Product::id.asc())
        .get()
        .await?;

    Ok(Json(
        products
            .into_iter()
            .map(|product| ListedProduct {
                id: product.id,
                name: product.name,
                price: product.price,
                per_order_limit: product.per_order_limit,
                available_quantity: product.stock,
            })
            .collect(),
    ))
}
