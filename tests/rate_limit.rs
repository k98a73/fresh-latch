// Tests may unwrap/expect: a panic is how a failing test reports itself. Production code is not exempt.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use laravel::rate_limit::TooManyAttempts;
use laravel::testing::prelude::*;

const ADMIN_KEY: &str = "catalog-test-key";
const KEY_HEADER: &str = "X-Admin-API-Key";
const OTHER_CLIENT: [u8; 4] = [203, 0, 113, 7];

// Given: A guest client that has used all 60 lookups allowed per minute
// When:  It sends one more lookup
// Then:  The first 60 are answered normally, and the 61st gets 429 with Retry-After
#[laravel::test]
async fn order_lookups_allow_60_a_minute_per_client_then_return_429(app: Application) {
    for _ in 0..60 {
        app.get("/orders/1?email=buyer@example.com").await.assert_status(404);
    }

    app.get("/orders/1?email=buyer@example.com")
        .await
        .assert_status(429)
        .assert_header_present("retry-after")
        .assert_error::<TooManyAttempts>();
}

// Given: A client that has exhausted its order-creation allowance (30 a minute)
// When:  It sends a 31st order request
// Then:  The 31st request gets 429 and Retry-After; the first 30 reached validation (422)
#[laravel::test]
async fn order_creation_allows_30_a_minute_then_returns_429(app: Application) {
    for _ in 0..30 {
        app.post("/orders").json(json!({})).await.assert_status(422);
    }

    app.post("/orders")
        .json(json!({}))
        .await
        .assert_status(429)
        .assert_header_present("retry-after")
        .assert_error::<TooManyAttempts>();
}

// Given: A client that has exhausted its payment allowance (30 a minute)
// When:  It records a 31st payment
// Then:  The 31st payment gets 429 and Retry-After; the first 30 reached the handler (404 for an unknown order)
#[laravel::test]
async fn payments_allow_30_a_minute_then_return_429(app: Application) {
    for _ in 0..30 {
        app.post("/orders/1/payment")
            .json(json!({ "email": "buyer@example.com", "outcome": "success" }))
            .await
            .assert_status(404);
    }

    app.post("/orders/1/payment")
        .json(json!({ "email": "buyer@example.com", "outcome": "success" }))
        .await
        .assert_status(429)
        .assert_header_present("retry-after");
}

// Given: A client that has exhausted its product-listing allowance (120 a minute)
// When:  It sends a 121st request
// Then:  The 120th is answered normally and the 121st gets 429
#[laravel::test]
async fn product_listing_allows_120_a_minute_then_returns_429(app: Application) {
    for _ in 0..120 {
        app.get("/products").await.assert_ok();
    }

    app.get("/products")
        .await
        .assert_status(429)
        .assert_header_present("retry-after");
}

// Given: A client whose order lookups are throttled
// When:  A different client (another address) looks up an order
// Then:  The other client is not throttled
#[laravel::test]
async fn one_throttled_client_does_not_limit_another(app: Application) {
    for _ in 0..60 {
        app.get("/orders/1?email=buyer@example.com").await.assert_status(404);
    }
    app.get("/orders/1?email=buyer@example.com").await.assert_status(429);

    app.get("/orders/1?email=buyer@example.com")
        .with_ip(OTHER_CLIENT)
        .await
        .assert_status(404);
}

// Given: A client whose order lookups are throttled
// When:  The same client creates an order
// Then:  Order creation has its own allowance and is not refused
#[laravel::test]
async fn each_throttled_route_keeps_its_own_allowance(app: Application) {
    for _ in 0..60 {
        app.get("/orders/1?email=buyer@example.com").await.assert_status(404);
    }
    app.get("/orders/1?email=buyer@example.com").await.assert_status(429);

    app.post("/orders").json(json!({})).await.assert_status(422);
}

// Given: An admin client making many requests
// When:  It sends 100 admin requests in one minute
// Then:  None is throttled, because the admin API is outside the guest limits
#[laravel::test]
async fn admin_routes_are_not_throttled(app: Application) {
    for _ in 0..100 {
        app.get("/admin/products")
            .header(KEY_HEADER, ADMIN_KEY)
            .await
            .assert_ok();
    }
}
