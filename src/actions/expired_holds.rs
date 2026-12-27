use laravel::db;
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::models::{Order, OrderItem, OrderStatus, Product};

pub struct ExpiredHoldRelease {
    pub candidates: usize,
    pub expired: usize,
}

/// Most orders one call releases. Later calls pick up the rest, so one request stays short.
pub const RELEASE_BATCH_SIZE: u64 = 100;

/// Releases every expired hold by running batches until none is left.
///
/// The scheduler endpoint uses this. A failing batch stops the run, so a candidate that keeps failing
/// cannot make the loop repeat forever.
pub async fn release_all() -> laravel::Result<ExpiredHoldRelease> {
    let mut total = ExpiredHoldRelease {
        candidates: 0,
        expired: 0,
    };

    loop {
        let batch = release_batch().await?;
        if batch.candidates == 0 {
            return Ok(total);
        }

        total.candidates += batch.candidates;
        total.expired += batch.expired;
    }
}

/// Releases at most one batch of expired holds.
pub async fn release_batch() -> laravel::Result<ExpiredHoldRelease> {
    let candidate_ids = Order::query()
        .filter(Order::status.eq(OrderStatus::Pending))
        // A stable function lets the index bound expires_at; clock_timestamp() is volatile...
        .filter(db::raw!("expires_at <= statement_timestamp()"))
        .order_by(Order::id)
        .limit(RELEASE_BATCH_SIZE)
        .pluck(Order::id)
        .await?;

    let mut report = ExpiredHoldRelease {
        candidates: candidate_ids.len(),
        expired: 0,
    };

    let mut failed = 0;
    for order_id in candidate_ids {
        match release_order(order_id).await {
            Ok(true) => report.expired += 1,
            Ok(false) => {}
            Err(error) => {
                failed += 1;
                tracing::error!(order_id, error = %error, "Failed to release an expired hold.");
            }
        }
    }

    if failed > 0 {
        return Err(laravel::Error::msg(format!(
            "Failed to release {failed} of {} expired hold candidate(s). {} expired successfully.",
            report.candidates, report.expired
        )));
    }

    Ok(report)
}

async fn release_order(order_id: u64) -> laravel::Result<bool> {
    db::transaction(async |_| {
        let Some(mut order) = Order::query()
            .filter(Order::id.eq(order_id))
            .lock_for_update()
            .first()
            .await?
        else {
            return Ok(false);
        };

        if order.status != OrderStatus::Pending || order.expires_at > db_now().await? {
            return Ok(false);
        }

        update!(order {
            status: OrderStatus::Expired
        })
        .await?;

        release_held_stock(order.id).await?;

        Ok(true)
    })
    .await
}

pub(crate) async fn release_held_stock(order_id: u64) -> laravel::Result<()> {
    let items = OrderItem::query()
        .filter(OrderItem::order_id.eq(order_id))
        .order_by(OrderItem::product_id)
        .get()
        .await?;

    for item in items {
        Product::query()
            .filter(Product::id.eq(item.product_id))
            .increment(Product::stock, item.quantity)
            .await?;
    }

    Ok(())
}

async fn db_now() -> laravel::Result<Timestamp> {
    db::query!("SELECT clock_timestamp()")
        .scalar::<Timestamp>()
        .await?
        .or_abort(500)
}
