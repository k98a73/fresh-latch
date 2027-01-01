// Tests may unwrap/expect: a panic is how a failing test reports itself. Production code is not exempt.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use app::models::{Order, Product};
use laravel::db;
use laravel::model::update;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::Value;

const ADMIN_KEY: &str = "catalog-test-key";
const KEY_HEADER: &str = "X-Admin-API-Key";
const ADMIN_PRODUCTS: &str = "/admin/products";
const BUYER: &str = "buyer@example.com";

#[laravel::test]
async fn admin_routes_require_a_valid_api_key(app: Application) {
    // Given: The admin API key is configured.
    // When: Every admin route is called without a key, with an empty key or with a wrong key.
    // Then: Each request receives the same 401 response.
    for request in [
        app.get(ADMIN_PRODUCTS),
        app.post(ADMIN_PRODUCTS),
        app.post("/admin/products/0/stock"),
        app.post("/admin/products/0/stock/reductions"),
    ] {
        for header in [None, Some(""), Some("catalog-test-bad")] {
            let request = request.clone();
            let response = match header {
                Some(key) => request.header(KEY_HEADER, key).await,
                None => request.await,
            };
            response.assert_status(401).assert_exact_json(json!({
                "message": "Invalid or missing admin API key."
            }));
        }
    }
}

#[laravel::test(app = app_without_admin_key)]
async fn an_empty_configured_key_denies_admin_access(app: Application) {
    // Given: The configured admin API key is empty.
    // When: A caller sends an empty key.
    // Then: The request receives 401.
    app.get(ADMIN_PRODUCTS)
        .header(KEY_HEADER, "")
        .await
        .assert_status(401)
        .assert_exact_json(json!({ "message": "Invalid or missing admin API key." }));
}

#[laravel::test(app = app_with_blank_admin_key)]
async fn a_whitespace_only_configured_key_denies_admin_access(app: Application) {
    // Given: The configured admin API key contains only whitespace.
    // When: A caller sends that value as a key.
    // Then: The request receives 401.
    app.get(ADMIN_PRODUCTS)
        .header(KEY_HEADER, "   ")
        .await
        .assert_status(401)
        .assert_exact_json(json!({ "message": "Invalid or missing admin API key." }));
}

#[laravel::test]
async fn admin_can_register_a_product_and_add_stock(app: Application) {
    // Given: A valid admin key and a product at the minimum price and per-order limit.
    // When: The admin registers it and adds one unit twice.
    // Then: Stock starts at zero and both lists reflect the accumulated quantity.
    let mut product = app
        .post(ADMIN_PRODUCTS)
        .header(KEY_HEADER, ADMIN_KEY)
        .json(json!({
            "name": "Rice",
            "price": 0,
            "per_order_limit": 1,
            "on_sale": true,
            "stock": 99
        }))
        .await
        .assert_status(201)
        .assert_json_path("stock", 0)
        .json();
    let id = product["id"].as_u64().unwrap();
    let stock_path = format!("/admin/products/{id}/stock");
    for _ in 0..2 {
        app.post(&stock_path)
            .header(KEY_HEADER, ADMIN_KEY)
            .json(json!({ "quantity": 1 }))
            .await
            .assert_status(204);
    }

    product["stock"] = json!(2);
    app.get(ADMIN_PRODUCTS)
        .header(KEY_HEADER, ADMIN_KEY)
        .await
        .assert_ok()
        .assert_exact_json(json!([product]));
    app.get("/products").await.assert_ok().assert_exact_json(json!([{
        "id": id,
        "name": "Rice",
        "price": 0,
        "per_order_limit": 1,
        "available_quantity": 2
    }]));
}

#[laravel::test]
async fn public_catalog_lists_only_on_sale_products_even_if_sold_out(app: Application) {
    // Given: An empty catalog, then a sold-out on-sale product and a stocked off-sale product.
    // When: A buyer and the admin list products.
    // Then: The buyer sees only the on-sale product, and the admin sees both in a no-store response.
    app.get("/products").await.assert_ok().assert_exact_json(json!([]));

    let on_sale = register_product(&app, "Rice", true).await;
    let mut off_sale = register_product(&app, "Tea", false).await;
    let id = off_sale["id"].as_u64().unwrap();
    app.post(format!("/admin/products/{id}/stock"))
        .header(KEY_HEADER, ADMIN_KEY)
        .json(json!({ "quantity": 3 }))
        .await
        .assert_status(204);
    off_sale["stock"] = json!(3);

    app.get("/products")
        .await
        .assert_ok()
        .assert_header_missing("cache-control")
        .assert_exact_json(json!([{
            "id": on_sale["id"],
            "name": "Rice",
            "price": 500,
            "per_order_limit": 2,
            "available_quantity": 0
        }]));
    app.get(ADMIN_PRODUCTS)
        .header(KEY_HEADER, ADMIN_KEY)
        .await
        .assert_ok()
        .assert_header("cache-control", "no-store")
        .assert_exact_json(json!([on_sale, off_sale]));
}

#[laravel::test]
async fn product_registration_rejects_invalid_input(app: Application) {
    // Given: Otherwise valid product attributes and one invalid or missing field per request.
    // When: The admin submits each product.
    // Then: The API responds with a field-level 422 and creates no products.
    for (field, value, message) in [
        ("name", Some(json!("")), "The name field is required."),
        ("name", Some(Value::Null), "The name field is required."),
        ("name", None, "The name field is required."),
        ("name", Some(json!("\0")), "The name field is required."),
        (
            "name",
            Some(json!("Rice\0Flour")),
            "The name field must not contain a NUL character.",
        ),
        (
            "name",
            Some(json!("a".repeat(256))),
            "The name field must not be greater than 255 characters.",
        ),
        ("price", Some(json!(-1)), "The price field must be at least 0."),
        ("price", Some(json!(0.5)), "The price field must be an integer."),
        (
            "per_order_limit",
            Some(json!(0)),
            "The per order limit field must be at least 1.",
        ),
        ("on_sale", Some(Value::Null), "The on sale field is required."),
    ] {
        let mut body = json!({ "name": "Rice", "price": 500, "per_order_limit": 2, "on_sale": true });
        if let Some(value) = value {
            body[field] = value;
        } else {
            body.as_object_mut().unwrap().remove(field);
        }
        app.post(ADMIN_PRODUCTS)
            .header(KEY_HEADER, ADMIN_KEY)
            .json(body)
            .await
            .assert_status(422)
            .assert_json_path("message", message)
            .assert_invalid_messages(&[(field, message)]);
    }
    app.get(ADMIN_PRODUCTS)
        .header(KEY_HEADER, ADMIN_KEY)
        .await
        .assert_ok()
        .assert_exact_json(json!([]));
}

#[laravel::test]
async fn product_registration_accepts_maximum_values(app: Application) {
    // Given: A name of 255 characters and integer fields at their maximum.
    // When: The admin registers the product.
    // Then: The API creates and returns the product with those values.
    let name = "a".repeat(255);
    app.post(ADMIN_PRODUCTS)
        .header(KEY_HEADER, ADMIN_KEY)
        .json(json!({ "name": name, "price": i32::MAX, "per_order_limit": i32::MAX, "on_sale": true }))
        .await
        .assert_status(201)
        .assert_json_path("name", name)
        .assert_json_path("price", i32::MAX)
        .assert_json_path("per_order_limit", i32::MAX);
}

#[laravel::test]
async fn stock_addition_requires_a_positive_integer(app: Application) {
    // Given: A product with no stock.
    // When: The admin submits nonpositive, null or out-of-range quantities.
    // Then: The API responds with a field-level 422 and stock remains zero.
    let product = register_product(&app, "Rice", true).await;
    let id = product["id"].as_u64().unwrap();
    let path = format!("/admin/products/{id}/stock");
    for (quantity, message) in [
        (json!(-1), "The quantity field must be at least 1."),
        (json!(0), "The quantity field must be at least 1."),
        (Value::Null, "The quantity field is required."),
        (
            json!(i64::from(i32::MAX) + 1),
            "The quantity field must be between -2147483648 and 2147483647.",
        ),
    ] {
        app.post(&path)
            .header(KEY_HEADER, ADMIN_KEY)
            .json(json!({ "quantity": quantity }))
            .await
            .assert_status(422)
            .assert_json_path("message", message)
            .assert_invalid_messages(&[("quantity", message)]);
    }
    app.get("/products")
        .await
        .assert_ok()
        .assert_json_path("0.available_quantity", 0);
}

#[laravel::test]
async fn stock_addition_rejects_overflow(app: Application) {
    // Given: A product filled to the maximum stock quantity.
    // When: The admin adds one more unit.
    // Then: The API responds with 409 and the original stock is preserved.
    let product = register_product(&app, "Rice", true).await;
    let id = product["id"].as_u64().unwrap();
    let path = format!("/admin/products/{id}/stock");
    app.post(&path)
        .header(KEY_HEADER, ADMIN_KEY)
        .json(json!({ "quantity": i32::MAX }))
        .await
        .assert_status(204);
    app.post(&path)
        .header(KEY_HEADER, ADMIN_KEY)
        .json(json!({ "quantity": 1 }))
        .await
        .assert_status(409)
        .assert_json_path("message", "Stock exceeds the maximum quantity.");
    app.get("/products")
        .await
        .assert_ok()
        .assert_json_path("0.available_quantity", i32::MAX);
}

#[laravel::test]
async fn adding_stock_to_an_unknown_product_returns_not_found(app: Application) {
    // Given: An empty catalog.
    // When: The admin adds stock with an unknown or negative product ID.
    // Then: The API responds with 404.
    for id in [42, -1] {
        app.post(format!("/admin/products/{id}/stock"))
            .header(KEY_HEADER, ADMIN_KEY)
            .json(json!({ "quantity": 1 }))
            .await
            .assert_status(404)
            .assert_json_path("message", "Product not found.");
    }
}

#[laravel::test]
async fn stock_addition_counts_held_quantities_toward_the_limit(app: Application) {
    // Given: Two of five units are held by a pending order.
    // When: The admin adds one unit more than the hold leaves room for, then exactly the room left.
    // Then: The first is rejected, the second accepted, and releasing the hold restores it to the maximum.
    let id = stocked_product(&app, 5).await;
    let order_id = place_order(&app, id, 2).await;

    add_stock(&app, id, i32::MAX - 4)
        .await
        .assert_status(409)
        .assert_json_path("message", "Stock exceeds the maximum quantity.");
    assert_available(&app, 3).await;

    add_stock(&app, id, i32::MAX - 5).await.assert_status(204);
    pay(&app, order_id, "failure").await;
    assert_available(&app, i32::MAX).await;
}

#[laravel::test]
async fn stock_addition_ignores_orders_that_no_longer_hold_stock(app: Application) -> laravel::Result<()> {
    // Given: A failed order and an expired order whose units are back in stock.
    // When: The admin fills the product to the maximum.
    // Then: The addition is accepted.
    let id = stocked_product(&app, 5).await;
    let failed = place_order(&app, id, 2).await;
    pay(&app, failed, "failure").await;
    let expired = place_order(&app, id, 2).await;
    let mut order = Order::find_or_fail(expired).await?;
    update!(order {
        expires_at: laravel::now().minus(1.minutes())
    })
    .await?;
    app.command("orders:release-expired-holds").await.assert_successful();

    add_stock(&app, id, i32::MAX - 5).await.assert_status(204);
    assert_available(&app, i32::MAX).await;

    Ok(())
}

#[laravel::test]
async fn stock_addition_ignores_confirmed_quantities(app: Application) {
    // Given: Two of five units are sold to a confirmed order, which never returns them.
    // When: The admin fills the remaining three units to the maximum.
    // Then: The addition is accepted.
    let id = stocked_product(&app, 5).await;
    let order_id = place_order(&app, id, 2).await;
    pay(&app, order_id, "success").await;

    add_stock(&app, id, i32::MAX - 3).await.assert_status(204);
    assert_available(&app, i32::MAX).await;
}

#[laravel::test]
async fn stock_addition_ignores_holds_on_other_products(app: Application) {
    // Given: A hold on another product only.
    // When: The admin fills an empty product to the maximum.
    // Then: The addition is accepted.
    let held = stocked_product(&app, 5).await;
    place_order(&app, held, 2).await;
    let other = register_product(&app, "Tea", true).await["id"].as_u64().unwrap();

    add_stock(&app, other, i32::MAX).await.assert_status(204);
}

// Given: A product and an Idempotency-Key that has added 5 units
// When:  The same key and quantity are sent again
// Then:  The retry responds 204 and the stock is added only once
#[laravel::test]
async fn a_retried_stock_addition_with_the_same_key_adds_the_stock_once(app: Application) -> laravel::Result<()> {
    let id = register_product(&app, "Rice", true).await["id"].as_u64().unwrap();
    add_stock_with_key(&app, id, 5, Some("restock-1"))
        .await
        .assert_status(204);

    add_stock_with_key(&app, id, 5, Some("restock-1"))
        .await
        .assert_status(204);

    assert_eq!(Product::find(id).await?.unwrap().stock, 5);
    Ok(())
}

// Given: A product
// When:  Two additions are sent without an Idempotency-Key
// Then:  Both apply, as before the key was introduced
#[laravel::test]
async fn stock_addition_without_a_key_applies_every_request(app: Application) -> laravel::Result<()> {
    let id = register_product(&app, "Rice", true).await["id"].as_u64().unwrap();

    add_stock_with_key(&app, id, 5, None).await.assert_status(204);
    add_stock_with_key(&app, id, 5, None).await.assert_status(204);

    assert_eq!(Product::find(id).await?.unwrap().stock, 10);
    Ok(())
}

// Given: An Idempotency-Key that added 5 units
// When:  The same key is sent with quantity 3
// Then:  The request is rejected with 422 and the stock is unchanged
#[laravel::test]
async fn reusing_a_key_for_a_different_quantity_is_rejected(app: Application) -> laravel::Result<()> {
    let id = register_product(&app, "Rice", true).await["id"].as_u64().unwrap();
    add_stock_with_key(&app, id, 5, Some("restock-1"))
        .await
        .assert_status(204);

    add_stock_with_key(&app, id, 3, Some("restock-1"))
        .await
        .assert_status(422)
        .assert_json_path(
            "message",
            "The Idempotency-Key was already used for a different request.",
        );

    assert_eq!(Product::find(id).await?.unwrap().stock, 5);
    Ok(())
}

// Given: A product
// When:  An empty key, and a key of 256 characters, are sent
// Then:  Both are rejected with a 422 on the Idempotency-Key field and the stock stays at 0
#[laravel::test]
async fn an_idempotency_key_must_be_between_1_and_255_characters(app: Application) -> laravel::Result<()> {
    let id = register_product(&app, "Rice", true).await["id"].as_u64().unwrap();
    let message = "The Idempotency-Key header must be 1 to 255 characters.";

    add_stock_with_key(&app, id, 1, Some(""))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("Idempotency-Key", message)]);
    add_stock_with_key(&app, id, 1, Some(&"k".repeat(256)))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("Idempotency-Key", message)]);
    add_stock_with_key(&app, id, 1, Some(&"k".repeat(255)))
        .await
        .assert_status(204);

    assert_eq!(Product::find(id).await?.unwrap().stock, 1);
    Ok(())
}

// Given: The same key used to add stock to product A
// When:  It is sent for product B
// Then:  Product B receives its stock, because keys are scoped to a product
#[laravel::test]
async fn an_idempotency_key_is_scoped_to_its_product(app: Application) -> laravel::Result<()> {
    let first = register_product(&app, "Rice", true).await["id"].as_u64().unwrap();
    let second = register_product(&app, "Tea", true).await["id"].as_u64().unwrap();
    add_stock_with_key(&app, first, 5, Some("restock-1"))
        .await
        .assert_status(204);

    add_stock_with_key(&app, second, 5, Some("restock-1"))
        .await
        .assert_status(204);

    assert_eq!(Product::find(second).await?.unwrap().stock, 5);
    Ok(())
}

// Given: A key recorded long ago (the database clock is moved back ten years)
// When:  The same key and quantity are sent again
// Then:  The key never expires, so the retry responds 204 and the stock is not added again
#[laravel::test]
async fn an_old_idempotency_key_still_suppresses_the_addition(app: Application) -> laravel::Result<()> {
    let id = register_product(&app, "Rice", true).await["id"].as_u64().unwrap();
    add_stock_with_key(&app, id, 5, Some("restock-1"))
        .await
        .assert_status(204);
    db::query!("UPDATE stock_addition_keys SET created_at = created_at - interval '3650 days'")
        .statement()
        .await?;

    add_stock_with_key(&app, id, 5, Some("restock-1"))
        .await
        .assert_status(204);

    assert_eq!(Product::find(id).await?.unwrap().stock, 5);
    Ok(())
}

#[laravel::test]
async fn stock_reduction_lowers_the_sellable_quantity(app: Application) -> laravel::Result<()> {
    // Given: A product with five units in stock.
    // When: The admin reduces the stock by two.
    // Then: The API responds 204 and three units remain sellable.
    let id = stocked_product(&app, 5).await;

    reduce_stock(&app, id, 2).await.assert_status(204);
    assert_available(&app, 3).await;
    Ok(())
}

#[laravel::test]
async fn stock_reduction_cannot_take_held_units(app: Application) -> laravel::Result<()> {
    // Given: Two of five units are held by a pending order, leaving three sellable.
    // When: The admin reduces by four, then by the three that are sellable.
    // Then: The first is rejected with 409 and leaves the stock unchanged. The second succeeds, and the hold still
    // restores its two units when the payment fails.
    let id = stocked_product(&app, 5).await;
    let order_id = place_order(&app, id, 2).await;

    reduce_stock(&app, id, 4)
        .await
        .assert_status(409)
        .assert_json_path("message", "Sellable stock is less than the quantity to reduce.");
    assert_available(&app, 3).await;

    reduce_stock(&app, id, 3).await.assert_status(204);
    assert_available(&app, 0).await;

    pay(&app, order_id, "failure").await;
    assert_available(&app, 2).await;
    Ok(())
}

#[laravel::test]
async fn stock_reduction_requires_a_positive_integer(app: Application) {
    // Given: A product with five units in stock.
    // When: The admin submits nonpositive or missing quantities.
    // Then: The API responds with a field-level 422 and stock remains five.
    let id = stocked_product(&app, 5).await;
    for (quantity, message) in [
        (json!(-1), "The quantity field must be at least 1."),
        (json!(0), "The quantity field must be at least 1."),
        (Value::Null, "The quantity field is required."),
    ] {
        app.post(format!("/admin/products/{id}/stock/reductions"))
            .header(KEY_HEADER, ADMIN_KEY)
            .json(json!({ "quantity": quantity }))
            .await
            .assert_status(422)
            .assert_json_path("message", message)
            .assert_invalid_messages(&[("quantity", message)]);
    }
    assert_available(&app, 5).await;
}

#[laravel::test]
async fn stock_reduction_for_an_unknown_product_returns_not_found(app: Application) {
    // Given: No product exists with the requested ID.
    // When: The admin reduces stock for an unknown or negative product ID.
    // Then: The API responds with 404.
    for id in [999_999_i64, -1] {
        app.post(format!("/admin/products/{id}/stock/reductions"))
            .header(KEY_HEADER, ADMIN_KEY)
            .json(json!({ "quantity": 1 }))
            .await
            .assert_status(404)
            .assert_json_path("message", "Product not found.");
    }
}

async fn reduce_stock(app: &Application, product_id: u64, quantity: i32) -> TestResponse {
    app.post(format!("/admin/products/{product_id}/stock/reductions"))
        .header(KEY_HEADER, ADMIN_KEY)
        .json(json!({ "quantity": quantity }))
        .await
}

fn app_without_admin_key() -> Application {
    app::testing::configure().with_env("ADMIN_API_KEY", "").create()
}

fn app_with_blank_admin_key() -> Application {
    app::testing::configure().with_env("ADMIN_API_KEY", "   ").create()
}

async fn register_product(app: &Application, name: &str, on_sale: bool) -> Value {
    app.post(ADMIN_PRODUCTS)
        .header(KEY_HEADER, ADMIN_KEY)
        .json(json!({ "name": name, "price": 500, "per_order_limit": 2, "on_sale": on_sale }))
        .await
        .assert_status(201)
        .json()
}

async fn stocked_product(app: &Application, quantity: i32) -> u64 {
    let id = register_product(app, "Rice", true).await["id"].as_u64().unwrap();
    add_stock(app, id, quantity).await.assert_status(204);
    id
}

async fn add_stock(app: &Application, product_id: u64, quantity: i32) -> TestResponse {
    app.post(format!("/admin/products/{product_id}/stock"))
        .header(KEY_HEADER, ADMIN_KEY)
        .json(json!({ "quantity": quantity }))
        .await
}

async fn add_stock_with_key(app: &Application, product_id: u64, quantity: i32, key: Option<&str>) -> TestResponse {
    let request = app
        .post(format!("/admin/products/{product_id}/stock"))
        .header(KEY_HEADER, ADMIN_KEY);
    let request = match key {
        Some(key) => request.header("Idempotency-Key", key),
        None => request,
    };
    request.json(json!({ "quantity": quantity })).await
}

async fn place_order(app: &Application, product_id: u64, quantity: i32) -> u64 {
    app.post("/orders")
        .json(json!({ "email": BUYER, "items": [{ "product_id": product_id, "quantity": quantity }] }))
        .await
        .assert_status(201)
        .json()["id"]
        .as_u64()
        .unwrap()
}

async fn pay(app: &Application, order_id: u64, outcome: &str) {
    app.post(format!("/orders/{order_id}/payment"))
        .json(json!({ "email": BUYER, "outcome": outcome }))
        .await
        .assert_ok();
}

async fn assert_available(app: &Application, quantity: i32) {
    app.get("/products")
        .await
        .assert_ok()
        .assert_json_path("0.available_quantity", quantity);
}
