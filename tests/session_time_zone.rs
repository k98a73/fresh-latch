//! Hold deadlines must be judged the same way whatever `TimeZone` the database session uses.
//!
//! The framework sets UTC when it connects, so these tests change the zone afterwards.
//! `refresh_database` keeps a whole test on one connection, so the change applies to every request.
// Tests may unwrap/expect: a panic is how a failing test reports itself. Production code is not exempt.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use app::actions::expired_holds;
use app::models::{Order, OrderStatus, Product};
use laravel::db::{self, AssertSqlSafe};
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};

const TOKYO: &str = "Asia/Tokyo";
const LOS_ANGELES: &str = "America/Los_Angeles";

#[laravel::test]
async fn a_live_order_is_not_a_release_candidate_in_a_session_ahead_of_utc(app: Application) -> laravel::Result<()> {
    // Given: an order placed in a UTC session, then a session switched to Tokyo.
    let product_id = stocked_product(&app).await;
    let order_id = place_order(&app, product_id).await;
    use_time_zone(TOKYO).await?;

    // When: expired holds are released.
    let report = expired_holds::release_batch().await?;

    // Then: the order is not even a candidate.
    assert_eq!((report.candidates, report.expired), (0, 0));
    assert_eq!(Order::find_or_fail(order_id).await?.status, OrderStatus::Pending);

    Ok(())
}

#[laravel::test]
async fn an_order_placed_in_a_session_ahead_of_utc_stays_payable(app: Application) -> laravel::Result<()> {
    // Given: a Tokyo session.
    use_time_zone(TOKYO).await?;
    let product_id = stocked_product(&app).await;

    // When: an order is placed.
    let earliest = laravel::now().plus(14.minutes()).timestamp();
    let order_id = place_order(&app, product_id).await;
    let latest = laravel::now().plus(16.minutes()).timestamp();

    // Then: its stored deadline is 15 minutes away, and it can still be paid.
    let deadline: Timestamp = Order::find_or_fail(order_id).await?.expires_at;
    assert!((earliest..latest).contains(&deadline), "unexpected deadline {deadline}");
    assert_eq!(expired_holds::release_batch().await?.candidates, 0);
    pay(&app, order_id).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn an_expired_order_is_refused_and_released_in_a_session_ahead_of_utc(app: Application) -> laravel::Result<()> {
    assert_expired_order_is_refused_and_released(&app, TOKYO).await
}

#[laravel::test]
async fn an_expired_order_is_refused_and_released_in_a_session_behind_utc(app: Application) -> laravel::Result<()> {
    assert_expired_order_is_refused_and_released(&app, LOS_ANGELES).await
}

#[laravel::test]
async fn an_order_that_expired_in_a_utc_session_is_released_in_a_session_behind_utc(
    _app: Application,
) -> laravel::Result<()> {
    // Given: an overdue order stored by a UTC session, then a session switched to Los Angeles.
    let order = create!(Order {
        email: "buyer@example.com",
        status: OrderStatus::Pending,
        expires_at: laravel::now().minus(1.minutes()),
    })
    .await?;
    use_time_zone(LOS_ANGELES).await?;

    // When: expired holds are released.
    let report = expired_holds::release_batch().await?;

    // Then: the order expires.
    assert_eq!((report.candidates, report.expired), (1, 1));
    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Expired);

    Ok(())
}

async fn assert_expired_order_is_refused_and_released(app: &Application, time_zone: &str) -> laravel::Result<()> {
    // Given: a non-UTC session and a pending order whose deadline passed a minute ago.
    use_time_zone(time_zone).await?;
    let product_id = stocked_product(app).await;
    let order = create!(Order {
        email: "buyer@example.com",
        status: OrderStatus::Pending,
        expires_at: laravel::now().minus(1.minutes()),
    })
    .await?;

    // When / Then: payment is refused.
    pay(app, order.id)
        .await
        .assert_status(409)
        .assert_json_path("message", "Order is no longer payable.");

    // When: expired holds are released.
    let report = expired_holds::release_batch().await?;

    // Then: the order expires. It holds no items, so stock is unchanged.
    assert_eq!((report.candidates, report.expired), (1, 1));
    assert_eq!(Order::find_or_fail(order.id).await?.status, OrderStatus::Expired);
    assert_eq!(Product::find(product_id).await?.unwrap().stock, 5);

    Ok(())
}

async fn use_time_zone(time_zone: &str) -> laravel::Result<()> {
    db::connection("postgres")?
        .query(AssertSqlSafe(format!("SET TIME ZONE '{time_zone}'")))
        .statement()
        .await?;

    let current = db::query!("SELECT current_setting('TimeZone')")
        .scalar::<String>()
        .await?;
    assert_eq!(current.as_deref(), Some(time_zone));

    Ok(())
}

async fn stocked_product(app: &Application) -> u64 {
    let product_id = app
        .post("/admin/products")
        .header("X-Admin-API-Key", "catalog-test-key")
        .json(json!({ "name": "Rice", "price": 500, "per_order_limit": 5, "on_sale": true }))
        .await
        .assert_status(201)
        .json()["id"]
        .as_u64()
        .unwrap();
    app.post(format!("/admin/products/{product_id}/stock"))
        .header("X-Admin-API-Key", "catalog-test-key")
        .json(json!({ "quantity": 5 }))
        .await
        .assert_status(204);

    product_id
}

async fn place_order(app: &Application, product_id: u64) -> u64 {
    app.post("/orders")
        .json(json!({ "email": "buyer@example.com", "items": [{ "product_id": product_id, "quantity": 1 }] }))
        .await
        .assert_status(201)
        .json()["id"]
        .as_u64()
        .unwrap()
}

async fn pay(app: &Application, order_id: u64) -> TestResponse {
    app.post(format!("/orders/{order_id}/payment"))
        .json(json!({ "email": "buyer@example.com", "outcome": "success" }))
        .await
}
