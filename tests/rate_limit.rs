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

const FRONT_END: [u8; 4] = [10, 0, 0, 1];

// Given: A guest client behind the Cloud Run front end (the peer), which appends the real client address
//        to X-Forwarded-For after any value the client sent
// When:  The client exhausts its order-lookup allowance while changing the leading forged X-Forwarded-For
//        entry on every request
// Then:  The 61st lookup is still throttled, because the forged entries do not change the client address
#[laravel::test]
async fn forged_forwarded_for_entries_do_not_change_the_rate_limit_key(app: Application) {
    for i in 0..60_u8 {
        app.get("/orders/1?email=buyer@example.com")
            .with_ip(FRONT_END)
            .header("X-Forwarded-For", format!("198.51.100.{i}, 203.0.113.7"))
            .await
            .assert_status(404);
    }

    app.get("/orders/1?email=buyer@example.com")
        .with_ip(FRONT_END)
        .header("X-Forwarded-For", "198.51.100.200, 203.0.113.7")
        .await
        .assert_status(429)
        .assert_header_present("retry-after");
}

// Given: The same front end, with a client whose allowance is exhausted
// When:  A different client (a different real address appended by the front end) looks up an order
// Then:  The other client has its own allowance and is not throttled
#[laravel::test]
async fn forwarded_for_real_client_address_keeps_separate_allowances(app: Application) {
    for _ in 0..60 {
        app.get("/orders/1?email=buyer@example.com")
            .with_ip(FRONT_END)
            .header("X-Forwarded-For", "203.0.113.7")
            .await
            .assert_status(404);
    }

    app.get("/orders/1?email=buyer@example.com")
        .with_ip(FRONT_END)
        .header("X-Forwarded-For", "198.51.100.9, 203.0.113.7")
        .await
        .assert_status(429);

    app.get("/orders/1?email=buyer@example.com")
        .with_ip(FRONT_END)
        .header("X-Forwarded-For", "198.51.100.9, 203.0.113.8")
        .await
        .assert_status(404);
}

fn app_with_rate_limit_disabled() -> Application {
    app::testing::configure()
        .with_env("RATE_LIMIT_ENABLED", "false")
        .create()
}

// Given: RATE_LIMIT_ENABLED=false (a verification environment)
// When:  One client looks up an order 61 times, past the 60 allowed per minute
// Then:  None is throttled; every lookup reaches the handler (404 for an unknown order)
#[laravel::test(app = app_with_rate_limit_disabled)]
async fn disabling_the_rate_limit_stops_order_lookups_from_being_throttled(app: Application) {
    for _ in 0..61 {
        app.get("/orders/1?email=buyer@example.com").await.assert_status(404);
    }
}

// Given: RATE_LIMIT_ENABLED=false
// When:  One client creates 31 orders, past the 30 allowed per minute
// Then:  None is throttled; every request reaches validation (422)
#[laravel::test(app = app_with_rate_limit_disabled)]
async fn disabling_the_rate_limit_stops_order_creation_from_being_throttled(app: Application) {
    for _ in 0..31 {
        app.post("/orders").json(json!({})).await.assert_status(422);
    }
}

// Given: RATE_LIMIT_ENABLED=false
// When:  One client records 31 payments, past the 30 allowed per minute
// Then:  None is throttled; every payment reaches the handler (404 for an unknown order)
#[laravel::test(app = app_with_rate_limit_disabled)]
async fn disabling_the_rate_limit_stops_payments_from_being_throttled(app: Application) {
    for _ in 0..31 {
        app.post("/orders/1/payment")
            .json(json!({ "email": "buyer@example.com", "outcome": "success" }))
            .await
            .assert_status(404);
    }
}

// Given: RATE_LIMIT_ENABLED=false
// When:  One client lists products 121 times, past the 120 allowed per minute
// Then:  None is throttled
#[laravel::test(app = app_with_rate_limit_disabled)]
async fn disabling_the_rate_limit_stops_product_listing_from_being_throttled(app: Application) {
    for _ in 0..121 {
        app.get("/products").await.assert_ok();
    }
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
