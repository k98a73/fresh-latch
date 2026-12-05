use laravel::model::{BelongsTo, model};

use crate::models::{Order, Product};

#[model]
pub struct OrderItem {
    pub id: u64,
    pub order_id: u64,
    pub product_id: u64,
    pub quantity: i32,
    pub unit_price: i32,

    #[belongs_to]
    pub order: BelongsTo<Order>,
    #[belongs_to]
    pub product: BelongsTo<Product>,
}
