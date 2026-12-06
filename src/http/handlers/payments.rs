use laravel::db;
use laravel::mail;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::mail::OrderConfirmed;
use crate::models::{Order, OrderItem, OrderStatus, Product};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum PaymentOutcome {
    Success,
    Failure,
}

#[laravel::input]
#[validate(anyone)]
pub struct NewPayment {
    #[validate(required, email, max_length(255))]
    pub email: String,
    pub outcome: PaymentOutcome,
}

#[derive(Serialize)]
pub struct RecordedPayment {
    id: u64,
    email: String,
    status: OrderStatus,
    expires_at: Timestamp,
}

pub async fn store(
    Params(order_id): Params<i64>,
    Valid(input): Valid<NewPayment>,
) -> laravel::Result<Json<RecordedPayment>> {
    let order_id = u64::try_from(order_id).map_err(|_| laravel::abort_with(404, "Order not found."))?;

    let order = db::transaction(async |_| {
        let Some(mut order) = Order::query()
            .filter(Order::id.eq(order_id))
            .filter(Order::email.eq(&input.email))
            .lock_for_update()
            .first()
            .await?
        else {
            laravel::abort!(404, "Order not found.");
        };

        let now = db::query!("SELECT clock_timestamp()")
            .scalar::<Timestamp>()
            .await?
            .or_abort(500)?;

        if order.status != OrderStatus::Pending || order.expires_at <= now {
            laravel::abort!(409, "Order is no longer payable.");
        }

        match input.outcome {
            PaymentOutcome::Success => {
                update!(order {
                    status: OrderStatus::Confirmed
                })
                .await?;
            }
            PaymentOutcome::Failure => {
                update!(order {
                    status: OrderStatus::Failed
                })
                .await?;

                let items = OrderItem::query()
                    .filter(OrderItem::order_id.eq(order.id))
                    .order_by(OrderItem::product_id)
                    .get()
                    .await?;

                for item in items {
                    Product::query()
                        .filter(Product::id.eq(item.product_id))
                        .increment(Product::stock, item.quantity)
                        .await?;
                }
            }
        }

        Ok(order)
    })
    .await?;

    if input.outcome == PaymentOutcome::Success {
        mail::to(&order.email)
            .send(OrderConfirmed { order_id: order.id })
            .await?;
    }

    Ok(Json(RecordedPayment {
        id: order.id,
        email: order.email,
        status: order.status,
        expires_at: order.expires_at,
    }))
}
