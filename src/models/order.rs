use laravel::model::{HasMany, model};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::OrderItem;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum OrderStatus {
    Pending,
    Confirmed,
    Failed,
    Expired,
}

#[model]
pub struct Order {
    pub id: u64,
    pub email: String,
    pub status: OrderStatus,
    pub expires_at: Timestamp,

    #[has_many]
    pub items: HasMany<OrderItem>,
}
