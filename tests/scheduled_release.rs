// Tests may unwrap/expect: a panic is how a failing test reports itself. Production code is not exempt.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use app::models::Order;
use laravel::db;
use laravel::model::update;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

const KEY: &str = "scheduler-test-key";
const KEY_HEADER: &str = "X-Scheduler-Key";
const RELEASE: &str = "/internal/expired-holds/release";

#[laravel::test]
async fn the_scheduler_releases_an_expired_hold(app: Application) -> laravel::Result<()> {
    // Given: a pending order holding 2 of 5 units whose deadline has passed.
    let (product_id, order_id) = held_order(&app).await;
    expire(order_id).await?;

    // When: the scheduler calls the release endpoint.
    let response = app.post(RELEASE).header(KEY_HEADER, KEY).await;

    // Then: it reports the release, and the order and stock reflect it.
    response
        .assert_ok()
        .assert_exact_json(json!({ "candidates": 1, "expired": 1 }));
    app.assert_database_has("orders", json!({ "id": order_id, "status": "expired" }))
        .await;
    app.assert_database_has("products", json!({ "id": product_id, "stock": 5 }))
        .await;

    Ok(())
}

#[laravel::test]
async fn a_hold_inside_its_deadline_is_left_alone(app: Application) {
    // Given: a pending order inside its deadline.
    let (product_id, order_id) = held_order(&app).await;

    // When: the scheduler calls the release endpoint.
    let response = app.post(RELEASE).header(KEY_HEADER, KEY).await;

    // Then: nothing is released.
    response
        .assert_ok()
        .assert_exact_json(json!({ "candidates": 0, "expired": 0 }));
    app.assert_database_has("orders", json!({ "id": order_id, "status": "pending" }))
        .await;
    app.assert_database_has("products", json!({ "id": product_id, "stock": 3 }))
        .await;
}

#[laravel::test]
async fn release_requires_the_scheduler_key(app: Application) -> laravel::Result<()> {
    // Given: an expired hold.
    let (_, order_id) = held_order(&app).await;
    expire(order_id).await?;

    // When: the endpoint is called without a key, with an empty or wrong key, or with the admin key.
    // Then: every call is rejected.
    for header in [
        None,
        Some(""),
        Some("scheduler-test"),
        Some("scheduler-test-bad"),
        Some("catalog-test-key"),
    ] {
        let request = app.post(RELEASE);
        let response = match header {
            Some(key) => request.header(KEY_HEADER, key).await,
            None => request.await,
        };
        response
            .assert_status(401)
            .assert_exact_json(json!({ "message": "Invalid or missing scheduler key." }));
    }
    app.assert_database_has("orders", json!({ "id": order_id, "status": "pending" }))
        .await;

    Ok(())
}

#[laravel::test(app = app_with_empty_key)]
async fn an_empty_configured_key_denies_release(app: Application) {
    // Given: the configured key is empty.
    // When: a caller sends an empty key.
    // Then: the request is rejected.
    app.post(RELEASE)
        .header(KEY_HEADER, "")
        .await
        .assert_status(401)
        .assert_exact_json(json!({ "message": "Invalid or missing scheduler key." }));
}

#[laravel::test(app = app_with_blank_key)]
async fn a_blank_configured_key_denies_release(app: Application) {
    // Given: the configured key is whitespace only.
    // When: a caller sends that value.
    // Then: the request is rejected.
    app.post(RELEASE)
        .header(KEY_HEADER, "   ")
        .await
        .assert_status(401)
        .assert_exact_json(json!({ "message": "Invalid or missing scheduler key." }));
}

#[laravel::test]
async fn a_failed_release_is_reported_as_a_server_error(app: Application) -> laravel::Result<()> {
    // Given: an expired hold whose stock cannot be returned without overflowing.
    let (product_id, order_id) = held_order(&app).await;
    expire(order_id).await?;
    db::query!("UPDATE products SET stock = 2147483647 WHERE id = {product_id}")
        .statement()
        .await?;

    // When: the scheduler calls the release endpoint.
    let response = app.post(RELEASE).header(KEY_HEADER, KEY).await;

    // Then: the call fails, and the order stays pending.
    response.assert_status(500);
    app.assert_database_has("orders", json!({ "id": order_id, "status": "pending" }))
        .await;

    Ok(())
}

#[laravel::test(app = app_with_trailing_newline_key)]
async fn a_trailing_newline_in_the_configured_key_is_ignored(app: Application) {
    // Given: the configured key ends with a newline, as a secret saved with echo does.
    // When: the scheduler sends the key without the newline.
    // Then: the call is accepted.
    app.post(RELEASE)
        .header(KEY_HEADER, KEY)
        .await
        .assert_ok()
        .assert_exact_json(json!({ "candidates": 0, "expired": 0 }));
}

#[laravel::test]
async fn one_call_releases_every_expired_hold_across_batches(app: Application) -> laravel::Result<()> {
    // Given: 101 pending orders, each holding 1 unit, whose deadline has passed.
    // The release runs in batches of 100, so this needs a second batch.
    let product_id = stocked_product(&app, 101).await;
    for index in 0..101_u8 {
        // Each order comes from its own client, so the guest order limit does not stop the setup.
        app.post("/orders")
            .with_ip([10, 0, 0, index])
            .json(json!({ "email": "buyer@example.com", "items": [{ "product_id": product_id, "quantity": 1 }] }))
            .await
            .assert_status(201);
    }
    db::query!("UPDATE orders SET expires_at = NOW() - INTERVAL '1 minute'")
        .statement()
        .await?;

    // When: the scheduler calls the release endpoint once.
    // Then: all 101 orders are released in that one call, and the stock is returned.
    app.post(RELEASE)
        .header(KEY_HEADER, KEY)
        .await
        .assert_ok()
        .assert_exact_json(json!({ "candidates": 101, "expired": 101 }));
    app.assert_database_has("products", json!({ "id": product_id, "stock": 101 }))
        .await;
    app.post(RELEASE)
        .header(KEY_HEADER, KEY)
        .await
        .assert_ok()
        .assert_exact_json(json!({ "candidates": 0, "expired": 0 }));

    Ok(())
}

async fn held_order(app: &Application) -> (u64, u64) {
    let product_id = stocked_product(app, 5).await;
    let order_id = place_order(app, product_id, 2).await;

    (product_id, order_id)
}

async fn stocked_product(app: &Application, stock: u64) -> u64 {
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
        .json(json!({ "quantity": stock }))
        .await
        .assert_status(204);

    product_id
}

async fn place_order(app: &Application, product_id: u64, quantity: u64) -> u64 {
    app.post("/orders")
        .json(json!({ "email": "buyer@example.com", "items": [{ "product_id": product_id, "quantity": quantity }] }))
        .await
        .assert_status(201)
        .json()["id"]
        .as_u64()
        .unwrap()
}

async fn expire(order_id: u64) -> laravel::Result<()> {
    let mut order = Order::find_or_fail(order_id).await?;
    update!(order {
        expires_at: laravel::now().minus(1.minutes())
    })
    .await?;

    Ok(())
}

fn app_with_empty_key() -> Application {
    app::testing::configure().with_env("SCHEDULER_KEY", "").create()
}

fn app_with_blank_key() -> Application {
    app::testing::configure().with_env("SCHEDULER_KEY", "   ").create()
}

fn app_with_trailing_newline_key() -> Application {
    app::testing::configure()
        .with_env("SCHEDULER_KEY", format!("{KEY}\n"))
        .create()
}
