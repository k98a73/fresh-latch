// Tests may unwrap/expect: a panic is how a failing test reports itself. Production code is not exempt.
#![allow(clippy::unwrap_used, clippy::expect_used)]
mod support;

use app::mail::OrderConfirmed;
use app::models::{Order, OrderStatus, Product};
use laravel::mail;
use laravel::model::create;
use laravel::task;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::Value;

const ADMIN_KEY: &str = "catalog-test-key";
const KEY_HEADER: &str = "X-Admin-API-Key";
const ADMIN_PRODUCTS: &str = "/admin/products";
const ORDERS: &str = "/orders";

fn payment_url(order_id: u64) -> String {
    format!("{ORDERS}/{order_id}/payment")
}

#[laravel::test]
async fn a_successful_payment_confirms_the_order_and_emails_the_buyer(app: Application) -> laravel::Result<()> {
    let product = register_product(&app, "Rice", true, 2).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 3).await;
    let order_id = place_order(&app, "buyer@example.com", &[(product_id, 2)]).await;

    let mail = mail::fake();

    app.post(payment_url(order_id))
        .json(json!({ "email": "buyer@example.com", "outcome": "success" }))
        .await
        .assert_ok()
        .assert_json_path("id", order_id)
        .assert_json_path("email", "buyer@example.com")
        .assert_json_path("status", "confirmed");

    app.assert_database_has("orders", json!({ "id": order_id, "status": "confirmed" }))
        .await;
    let product = Product::find(product_id).await?.unwrap();
    assert_eq!(product.stock, 1);

    mail.assert_queued_times::<OrderConfirmed>(1);
    mail.assert_queued_where::<OrderConfirmed>(|queued| {
        queued.mailable().order_id == order_id && queued.has_to("buyer@example.com")
    });

    Ok(())
}

#[laravel::test]
async fn a_failed_payment_fails_the_order_and_releases_the_held_stock(app: Application) -> laravel::Result<()> {
    let rice = register_product(&app, "Rice", true, 5).await;
    let rice_id = rice["id"].as_u64().unwrap();
    add_stock(&app, rice_id, 5).await;
    let tea = register_product(&app, "Tea", true, 5).await;
    let tea_id = tea["id"].as_u64().unwrap();
    add_stock(&app, tea_id, 4).await;
    let order_id = place_order(&app, "buyer@example.com", &[(tea_id, 1), (rice_id, 2)]).await;

    let mail = mail::fake();

    app.post(payment_url(order_id))
        .json(json!({ "email": "buyer@example.com", "outcome": "failure" }))
        .await
        .assert_ok()
        .assert_json_path("status", "failed");

    app.assert_database_has("orders", json!({ "id": order_id, "status": "failed" }))
        .await;
    assert_eq!(Product::find(rice_id).await?.unwrap().stock, 5);
    assert_eq!(Product::find(tea_id).await?.unwrap().stock, 4);
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn payment_replies_404_to_an_unknown_order_or_an_email_mismatch(app: Application) -> laravel::Result<()> {
    let product = register_product(&app, "Rice", true, 2).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 3).await;
    let order_id = place_order(&app, "buyer@example.com", &[(product_id, 1)]).await;

    let mut bodies = Vec::new();
    for (url, email) in [
        (payment_url(order_id), "other@example.com"),
        (payment_url(order_id + 100), "buyer@example.com"),
        (payment_url(order_id + 100), "other@example.com"),
    ] {
        let response = app
            .post(url)
            .json(json!({ "email": email, "outcome": "success" }))
            .await
            .assert_status(404)
            .assert_json_path("message", "Order not found.")
            .json();
        bodies.push(response);
    }
    assert!(bodies.iter().all(|body| body == &bodies[0]));

    app.assert_database_has("orders", json!({ "id": order_id, "status": "pending" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn payment_rejects_terminal_and_expired_orders_with_a_conflict(app: Application) -> laravel::Result<()> {
    let product = register_product(&app, "Rice", true, 5).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 10).await;

    let confirmed = place_order(&app, "buyer@example.com", &[(product_id, 1)]).await;
    app.post(payment_url(confirmed))
        .json(json!({ "email": "buyer@example.com", "outcome": "success" }))
        .await
        .assert_ok();
    let failed = place_order(&app, "buyer@example.com", &[(product_id, 1)]).await;
    app.post(payment_url(failed))
        .json(json!({ "email": "buyer@example.com", "outcome": "failure" }))
        .await
        .assert_ok();
    let expired_status = create!(Order {
        email: "buyer@example.com",
        status: OrderStatus::Expired,
        expires_at: laravel::now().plus(15.minutes()),
    })
    .await?;
    let past_deadline = create!(Order {
        email: "buyer@example.com",
        status: OrderStatus::Pending,
        expires_at: laravel::now().minus(1.minutes()),
    })
    .await?;

    for order_id in [confirmed, failed, expired_status.id, past_deadline.id] {
        for outcome in ["success", "failure"] {
            app.post(payment_url(order_id))
                .json(json!({ "email": "buyer@example.com", "outcome": outcome }))
                .await
                .assert_status(409)
                .assert_json_path("message", "Order is no longer payable.");
        }
    }

    Ok(())
}

#[laravel::test]
async fn payment_rejects_missing_or_invalid_input(app: Application) -> laravel::Result<()> {
    let product = register_product(&app, "Rice", true, 2).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 3).await;
    let order_id = place_order(&app, "buyer@example.com", &[(product_id, 1)]).await;

    for (email, message) in [
        (json!("not-an-email"), "The email field must be a valid email address."),
        (json!(""), "The email field is required."),
        (Value::Null, "The email field is required."),
    ] {
        app.post(payment_url(order_id))
            .json(json!({ "email": email, "outcome": "success" }))
            .await
            .assert_status(422)
            .assert_json_path("message", message)
            .assert_invalid_messages(&[("email", message)]);
    }

    for body in [
        json!({ "outcome": "success" }),
        json!({ "email": "buyer@example.com" }),
        json!({ "email": "buyer@example.com", "outcome": "maybe" }),
        json!({ "email": "buyer@example.com", "outcome": Value::Null }),
    ] {
        app.post(payment_url(order_id)).json(body).await.assert_status(422);
    }

    app.assert_database_has("orders", json!({ "id": order_id, "status": "pending" }))
        .await;

    Ok(())
}

#[laravel::test(app = support::race_app)]
async fn concurrent_successful_payments_confirm_once_and_email_once(app: Application) -> laravel::Result<()> {
    let product = register_product(&app, "Rice", true, 5).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 5).await;
    let order_id = place_order(&app, "buyer@example.com", &[(product_id, 2)]).await;

    let mail = mail::fake();

    let statuses = support::contend(
        "orders",
        order_id,
        10,
        task::map(0..10, 10, async |_| {
            let response = app
                .post(payment_url(order_id))
                .json(json!({ "email": "buyer@example.com", "outcome": "success" }))
                .await;
            Ok::<u16, laravel::Error>(response.status().as_u16())
        }),
    )
    .await?;

    assert_eq!(statuses.iter().filter(|&&status| status == 200).count(), 1);
    assert_eq!(statuses.iter().filter(|&&status| status == 409).count(), 9);

    app.assert_database_has("orders", json!({ "id": order_id, "status": "confirmed" }))
        .await;
    assert_eq!(Product::find(product_id).await?.unwrap().stock, 3);
    mail.assert_queued_times::<OrderConfirmed>(1);

    Ok(())
}

#[laravel::test(app = support::race_app)]
async fn concurrent_failed_payments_fail_once_and_release_once(app: Application) -> laravel::Result<()> {
    let product = register_product(&app, "Rice", true, 5).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 5).await;
    let order_id = place_order(&app, "buyer@example.com", &[(product_id, 2)]).await;

    let mail = mail::fake();

    let statuses = support::contend(
        "orders",
        order_id,
        10,
        task::map(0..10, 10, async |_| {
            let response = app
                .post(payment_url(order_id))
                .json(json!({ "email": "buyer@example.com", "outcome": "failure" }))
                .await;
            Ok::<u16, laravel::Error>(response.status().as_u16())
        }),
    )
    .await?;

    assert_eq!(statuses.iter().filter(|&&status| status == 200).count(), 1);
    assert_eq!(statuses.iter().filter(|&&status| status == 409).count(), 9);

    app.assert_database_has("orders", json!({ "id": order_id, "status": "failed" }))
        .await;
    assert_eq!(Product::find(product_id).await?.unwrap().stock, 5);
    mail.assert_nothing_sent();

    Ok(())
}

async fn register_product(app: &Application, name: &str, on_sale: bool, per_order_limit: i32) -> Value {
    app.post(ADMIN_PRODUCTS)
        .header(KEY_HEADER, ADMIN_KEY)
        .json(json!({ "name": name, "price": 500, "per_order_limit": per_order_limit, "on_sale": on_sale }))
        .await
        .assert_status(201)
        .json()
}

async fn add_stock(app: &Application, product_id: u64, quantity: i32) {
    app.post(format!("/admin/products/{product_id}/stock"))
        .header(KEY_HEADER, ADMIN_KEY)
        .json(json!({ "quantity": quantity }))
        .await
        .assert_status(204);
}

async fn place_order(app: &Application, email: &str, items: &[(u64, i32)]) -> u64 {
    let items: Vec<Value> = items
        .iter()
        .map(|&(product_id, quantity)| json!({ "product_id": product_id, "quantity": quantity }))
        .collect();

    app.post(ORDERS)
        .json(json!({ "email": email, "items": items }))
        .await
        .assert_status(201)
        .json()["id"]
        .as_u64()
        .unwrap()
}
