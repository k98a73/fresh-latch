use laravel::http::Created;
use laravel::model::create;
use laravel::prelude::*;

use crate::models::Product;

#[laravel::input(fills = Product)]
#[validate(anyone)]
pub struct NewProduct {
    #[validate(
        required,
        max_length(255),
        not_regex(r"\x00").message("The :attribute field must not contain a NUL character."),
    )]
    pub name: String,
    #[validate(min_value(0))]
    pub price: i32,
    #[validate(min_value(1))]
    pub per_order_limit: i32,
    pub on_sale: bool,
}

pub async fn index() -> laravel::Result<Json<Vec<Product>>> {
    let products = Product::query().order_by(Product::id.asc()).get().await?;
    Ok(Json(products))
}

pub async fn store(Valid(input): Valid<NewProduct>) -> laravel::Result<Created<Product>> {
    let product = create!(Product { ..input }).await?;
    Ok(Created(product))
}
