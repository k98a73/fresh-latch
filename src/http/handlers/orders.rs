use std::collections::HashSet;

use laravel::db;
use laravel::http::Created;
use laravel::model::create;
use laravel::prelude::*;
use laravel::time::Timestamp;
use laravel::validation::InvalidInput;
use serde::Serialize;

use crate::models::{Order, OrderItem, OrderStatus, Product, normalize_email};

#[laravel::input]
#[validate(anyone)]
pub struct NewOrder {
    #[validate(required, email, max_length(255))]
    pub email: String,
    #[validate(required, min_items(1), max_items(50))]
    pub items: Vec<NewOrderItem>,
}

#[laravel::input]
pub struct NewOrderItem {
    #[validate(min_value(1))]
    pub product_id: u64,
    #[validate(min_value(1))]
    pub quantity: i32,
}

#[derive(Serialize)]
pub struct StoredOrder {
    id: u64,
    email: String,
    status: OrderStatus,
    expires_at: Timestamp,
    items: Vec<StoredOrderItem>,
}

#[derive(Serialize)]
pub struct StoredOrderItem {
    product_id: u64,
    quantity: i32,
    unit_price: i32,
}

#[laravel::query]
pub struct OrderLookup {
    #[validate(required, email, max_length(255))]
    pub email: String,
}

pub async fn store(Valid(input): Valid<NewOrder>) -> laravel::Result<Created<StoredOrder>> {
    let mut errors = InvalidInput::new();
    let mut seen = HashSet::with_capacity(input.items.len());
    let mut lines = Vec::with_capacity(input.items.len());

    for (index, item) in input.items.iter().enumerate() {
        if !seen.insert(item.product_id) {
            errors.add(
                format!("items.{index}.product_id"),
                "The product_id field has a duplicate value.",
            );
            continue;
        }

        // Products are keyed by bigint, so an id above i64::MAX cannot match one. Treat it as invalid, not as a server error.
        let product = match i64::try_from(item.product_id) {
            Ok(_) => Product::find(item.product_id).await?,
            Err(_) => None,
        };

        match product {
            Some(product) if product.on_sale => {
                if item.quantity > product.per_order_limit {
                    errors.add(
                        format!("items.{index}.quantity"),
                        format!(
                            "The quantity field must not be greater than {}.",
                            product.per_order_limit
                        ),
                    );
                } else {
                    lines.push((product, item.quantity));
                }
            }
            _ => {
                errors.add(
                    format!("items.{index}.product_id"),
                    format!("The selected items.{index}.product_id is invalid."),
                );
            }
        }
    }

    if !errors.is_empty() {
        return Err(errors.into());
    }

    lines.sort_by_key(|(product, _)| product.id);

    let (order, items) = db::transaction(async |_| {
        for (product, quantity) in &lines {
            let held = Product::query()
                .filter(Product::id.eq(product.id))
                .filter(Product::on_sale.eq(true))
                .filter(Product::per_order_limit.ge(*quantity))
                .filter(Product::stock.ge(*quantity))
                .decrement(Product::stock, *quantity)
                .await?;

            if held == 0 {
                laravel::abort!(409, format!("Insufficient stock for product {}.", product.id));
            }
        }

        // The deadline uses the database clock, the same clock that payments and releases compare against.
        // Whole seconds keep the response format unchanged.
        let expires_at = db::query!("SELECT date_trunc('second', clock_timestamp()) + interval '15 minutes'")
            .scalar::<Timestamp>()
            .await?
            .or_abort(500)?;

        let order = create!(Order {
            email: normalize_email(&input.email),
            status: OrderStatus::Pending,
            expires_at: expires_at,
        })
        .await?;

        let mut items = Vec::with_capacity(lines.len());
        for (product, quantity) in &lines {
            items.push(
                create!(OrderItem {
                    order: &order,
                    product: product,
                    quantity: *quantity,
                    unit_price: product.price,
                })
                .await?,
            );
        }

        Ok((order, items))
    })
    .await?;

    Ok(Created(StoredOrder {
        id: order.id,
        email: order.email,
        status: order.status,
        expires_at: order.expires_at,
        items: items
            .into_iter()
            .map(|item| StoredOrderItem {
                product_id: item.product_id,
                quantity: item.quantity,
                unit_price: item.unit_price,
            })
            .collect(),
    }))
}

pub async fn show(
    Params(order_id): Params<i64>,
    Query(lookup): Query<OrderLookup>,
) -> laravel::Result<Json<StoredOrder>> {
    let order_id = u64::try_from(order_id).map_err(|_| laravel::abort_with(404, "Order not found."))?;

    let email = normalize_email(&lookup.email);
    let Some(order) = Order::query()
        .filter(Order::id.eq(order_id))
        .filter(Order::email.eq(&email))
        .first()
        .await?
    else {
        laravel::abort!(404, "Order not found.");
    };

    let items = OrderItem::query()
        .filter(OrderItem::order_id.eq(order.id))
        .order_by(OrderItem::product_id)
        .get()
        .await?;

    Ok(Json(StoredOrder {
        id: order.id,
        email: order.email,
        status: order.status,
        expires_at: order.expires_at,
        items: items
            .into_iter()
            .map(|item| StoredOrderItem {
                product_id: item.product_id,
                quantity: item.quantity,
                unit_price: item.unit_price,
            })
            .collect(),
    }))
}
