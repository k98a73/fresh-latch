// Tests may unwrap/expect: a panic is how a failing test reports itself. Production code is not exempt.
#![allow(clippy::unwrap_used, clippy::expect_used)]
mod support;

use app::actions::expired_holds;
use app::models::{Order, OrderStatus, Product};
use laravel::db;
use laravel::model::{create, update};
use laravel::task;
use laravel::testing::prelude::*;
use laravel::time::{Timestamp, ToSpan};
use serde_json::Value;

const ADMIN_KEY: &str = "catalog-test-key";
const KEY_HEADER: &str = "X-Admin-API-Key";
const ADMIN_PRODUCTS: &str = "/admin/products";
const ORDERS: &str = "/orders";
const RELEASE: &str = "orders:release-expired-holds";
const MORE_MAY_REMAIN: &str = "More expired orders may remain.";

fn payment_url(order_id: u64) -> String {
    format!("{ORDERS}/{order_id}/payment")
}

#[laravel::test]
async fn an_expired_pending_order_becomes_expired_and_restores_its_stock(app: Application) -> laravel::Result<()> {
    // Given: a pending order holding 2 of 5 units whose deadline has passed.
    let product = register_product(&app, "Rice", true, 5).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 5).await;
    let order_id = place_order(&app, "buyer@example.com", &[(product_id, 2)]).await;
    expire_at(order_id, db_now().await?).await?;

    // When: the release-expired-holds command runs.
    app.command(RELEASE).await.assert_successful();

    // Then: the order is expired and the held units are back in stock.
    app.assert_database_has("orders", json!({ "id": order_id, "status": "expired" }))
        .await;
    assert_eq!(Product::find(product_id).await?.unwrap().stock, 5);

    Ok(())
}

#[laravel::test]
async fn an_expired_order_restores_every_products_stock(app: Application) -> laravel::Result<()> {
    // Given: an expired pending order holding units of two products.
    let rice = register_product(&app, "Rice", true, 5).await;
    let rice_id = rice["id"].as_u64().unwrap();
    add_stock(&app, rice_id, 10).await;
    let tea = register_product(&app, "Tea", true, 5).await;
    let tea_id = tea["id"].as_u64().unwrap();
    add_stock(&app, tea_id, 8).await;
    let order_id = place_order(&app, "buyer@example.com", &[(tea_id, 3), (rice_id, 2)]).await;
    expire_at(order_id, db_now().await?).await?;

    // When: the release batch runs.
    app.command(RELEASE).await.assert_successful();

    // Then: the order is expired and both products get their full stock back.
    app.assert_database_has("orders", json!({ "id": order_id, "status": "expired" }))
        .await;
    assert_eq!(Product::find(rice_id).await?.unwrap().stock, 10);
    assert_eq!(Product::find(tea_id).await?.unwrap().stock, 8);

    Ok(())
}

#[laravel::test]
async fn the_command_succeeds_and_reports_how_many_orders_it_expired(app: Application) -> laravel::Result<()> {
    // Given: one expired pending order and one still within its deadline.
    let product = register_product(&app, "Rice", true, 5).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 5).await;
    let expired = place_order(&app, "buyer@example.com", &[(product_id, 1)]).await;
    expire_at(expired, db_now().await?).await?;
    let live = place_order(&app, "buyer@example.com", &[(product_id, 1)]).await;

    // When: the command runs.
    let result = app.command(RELEASE).await;

    // Then: it exits successfully and reports the one expired candidate.
    result
        .assert_successful()
        .assert_error_output_contains("Expired 1 of 1");

    app.assert_database_has("orders", json!({ "id": expired, "status": "expired" }))
        .await;
    app.assert_database_has("orders", json!({ "id": live, "status": "pending" }))
        .await;

    Ok(())
}

#[laravel::test]
async fn an_unexpired_pending_order_stays_pending_and_keeps_its_stock(app: Application) -> laravel::Result<()> {
    // Given: a pending order well inside its 15-minute deadline.
    let product = register_product(&app, "Rice", true, 5).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 5).await;
    let order_id = place_order(&app, "buyer@example.com", &[(product_id, 2)]).await;

    // When: the release batch runs.
    app.command(RELEASE)
        .await
        .assert_successful()
        .assert_error_output_contains("Expired 0 of 0");

    // Then: the order is untouched and the stock stays held.
    app.assert_database_has("orders", json!({ "id": order_id, "status": "pending" }))
        .await;
    assert_eq!(Product::find(product_id).await?.unwrap().stock, 3);

    Ok(())
}

#[laravel::test]
async fn confirmed_failed_and_expired_orders_are_left_alone(app: Application) -> laravel::Result<()> {
    // Given: one order per terminal status; the confirmed order keeps 1 unit held.
    let product = register_product(&app, "Rice", true, 5).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 10).await;
    let confirmed = place_order(&app, "buyer@example.com", &[(product_id, 1)]).await;
    app.post(payment_url(confirmed))
        .json(json!({ "email": "buyer@example.com", "outcome": "success" }))
        .await
        .assert_ok();
    let failed = place_order(&app, "buyer@example.com", &[(product_id, 2)]).await;
    app.post(payment_url(failed))
        .json(json!({ "email": "buyer@example.com", "outcome": "failure" }))
        .await
        .assert_ok();
    let expired = create!(Order {
        email: "buyer@example.com",
        status: OrderStatus::Expired,
        expires_at: laravel::now().minus(1.minutes()),
    })
    .await?;

    // When: the release batch runs.
    app.command(RELEASE)
        .await
        .assert_successful()
        .assert_error_output_contains("Expired 0 of 0");

    // Then: every status and the remaining stock are unchanged.
    for (order_id, status) in [(confirmed, "confirmed"), (failed, "failed"), (expired.id, "expired")] {
        app.assert_database_has("orders", json!({ "id": order_id, "status": status }))
            .await;
    }
    assert_eq!(Product::find(product_id).await?.unwrap().stock, 9);

    Ok(())
}

#[laravel::test]
async fn rerunning_the_command_does_not_restore_stock_twice(app: Application) -> laravel::Result<()> {
    // Given: an expired pending order already processed once.
    let product = register_product(&app, "Rice", true, 5).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 5).await;
    let order_id = place_order(&app, "buyer@example.com", &[(product_id, 2)]).await;
    expire_at(order_id, db_now().await?).await?;
    app.command(RELEASE)
        .await
        .assert_successful()
        .assert_error_output_contains("Expired 1 of 1");

    // When: the command runs again.
    app.command(RELEASE)
        .await
        .assert_successful()
        .assert_error_output_contains("Expired 0 of 0");

    // Then: the stock is still exactly the original amount, not restored twice.
    app.assert_database_has("orders", json!({ "id": order_id, "status": "expired" }))
        .await;
    assert_eq!(Product::find(product_id).await?.unwrap().stock, 5);

    Ok(())
}

#[laravel::test]
async fn one_failed_release_does_not_stop_later_orders_and_the_command_fails(app: Application) -> laravel::Result<()> {
    // Given: the first candidate cannot restore stock because the increment overflows,
    // while the later candidate can expire normally.
    let broken = register_product(&app, "Broken rice", true, 1).await;
    let broken_product_id = broken["id"].as_u64().unwrap();
    add_stock(&app, broken_product_id, 1).await;
    let broken_order = place_order(&app, "buyer@example.com", &[(broken_product_id, 1)]).await;
    expire_at(broken_order, db_now().await?).await?;
    let mut broken_product = Product::find_or_fail(broken_product_id).await?;
    update!(broken_product { stock: i32::MAX }).await?;

    let valid = register_product(&app, "Tea", true, 2).await;
    let valid_product_id = valid["id"].as_u64().unwrap();
    add_stock(&app, valid_product_id, 3).await;
    let valid_order = place_order(&app, "buyer@example.com", &[(valid_product_id, 2)]).await;
    expire_at(valid_order, db_now().await?).await?;

    // When: the release batch runs.
    let result = app.command(RELEASE).await;

    // Then: the batch reports failure, the broken order stays pending, and the
    // later valid order is still expired with its stock restored.
    result
        .assert_failed()
        .assert_error_output_contains("Failed to release 1 of 2 expired hold candidate(s).");
    app.assert_database_has("orders", json!({ "id": broken_order, "status": "pending" }))
        .await;
    app.assert_database_has("orders", json!({ "id": valid_order, "status": "expired" }))
        .await;
    assert_eq!(Product::find(valid_product_id).await?.unwrap().stock, 3);

    Ok(())
}

#[laravel::test]
async fn a_full_batch_warns_that_more_expired_orders_may_remain(app: Application) -> laravel::Result<()> {
    // Given: 101 expired pending orders, one more than a single run releases.
    create_expired_orders(101).await?;

    // When: the command runs twice.
    // Then: the full first batch warns about the rest, and the second run does not.
    app.command(RELEASE)
        .await
        .assert_successful()
        .assert_error_output_contains("Expired 100 of 100")
        .assert_error_output_contains(MORE_MAY_REMAIN);
    app.command(RELEASE)
        .await
        .assert_successful()
        .assert_error_output_contains("Expired 1 of 1")
        .assert_error_output_missing(MORE_MAY_REMAIN);

    Ok(())
}

#[laravel::test]
async fn a_batch_one_short_of_full_does_not_warn(app: Application) -> laravel::Result<()> {
    // Given: 99 expired pending orders, one fewer than a full batch.
    create_expired_orders(99).await?;

    // When: the command runs.
    // Then: it reports every order and gives no warning.
    app.command(RELEASE)
        .await
        .assert_successful()
        .assert_error_output_contains("Expired 99 of 99")
        .assert_error_output_missing(MORE_MAY_REMAIN);

    Ok(())
}

#[laravel::test]
async fn an_exactly_full_batch_warns_even_when_nothing_remains(app: Application) -> laravel::Result<()> {
    // Given: exactly 100 expired pending orders, which the command cannot tell apart from more.
    create_expired_orders(100).await?;

    // When: the command runs twice.
    // Then: the first run warns, and the second finds nothing and does not.
    app.command(RELEASE)
        .await
        .assert_successful()
        .assert_error_output_contains("Expired 100 of 100")
        .assert_error_output_contains(MORE_MAY_REMAIN);
    app.command(RELEASE)
        .await
        .assert_successful()
        .assert_error_output_contains("Expired 0 of 0")
        .assert_error_output_missing(MORE_MAY_REMAIN);

    Ok(())
}

#[laravel::test]
async fn one_release_all_call_stops_at_the_batch_limit_and_the_next_call_takes_the_rest(
    _app: Application,
) -> laravel::Result<()> {
    // Given: one more expired pending order than a single release_all call may process.
    let limit = expired_holds::MAX_BATCHES_PER_RELEASE_ALL;
    let per_batch = expired_holds::RELEASE_BATCH_SIZE as usize;
    let remaining = 1;
    create_expired_orders(limit * per_batch + remaining).await?;

    // When: release_all runs once, then again.
    let first = expired_holds::release_all().await?;
    let second = expired_holds::release_all().await?;

    // Then: the first call stops at the limit and reports only what it released,
    // and the second call takes the one order left over.
    assert_eq!(first.candidates, limit * per_batch);
    assert_eq!(first.expired, limit * per_batch);
    assert_eq!(second.candidates, remaining);
    assert_eq!(second.expired, remaining);

    Ok(())
}

#[laravel::test(app = support::race_app)]
async fn concurrent_batches_expire_the_same_order_and_release_its_stock_once(app: Application) -> laravel::Result<()> {
    // Given: an expired pending order visible to every batch run.
    let product = register_product(&app, "Rice", true, 5).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 5).await;
    let order_id = place_order(&app, "buyer@example.com", &[(product_id, 2)]).await;
    expire_at(order_id, db_now().await?).await?;

    // When: eight batch runs race on the same order.
    let reports = support::contend(
        "orders",
        order_id,
        8,
        task::map(0..8, 8, async |_| {
            let report = expired_holds::release_batch().await?;
            Ok::<(usize, usize), laravel::Error>((report.candidates, report.expired))
        }),
    )
    .await?;

    // Then: exactly one run performs the transition; the rest see it already done.
    assert_eq!(reports.iter().map(|report| report.1).sum::<usize>(), 1);
    app.assert_database_has("orders", json!({ "id": order_id, "status": "expired" }))
        .await;
    assert_eq!(Product::find(product_id).await?.unwrap().stock, 5);

    Ok(())
}

#[laravel::test(app = support::race_app)]
async fn a_failed_payment_racing_the_batch_after_the_deadline_releases_stock_once(
    app: Application,
) -> laravel::Result<()> {
    // Given: a pending order already past its deadline, so payment can no longer win.
    let product = register_product(&app, "Rice", true, 5).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 5).await;
    let order_id = place_order(&app, "buyer@example.com", &[(product_id, 2)]).await;
    expire_at(order_id, db_now().await?).await?;

    // When: failed payments and batch runs race on the order lock.
    let statuses = support::contend(
        "orders",
        order_id,
        8,
        task::map(0..8, 8, async |index| {
            if index % 2 == 0 {
                let response = app
                    .post(payment_url(order_id))
                    .json(json!({ "email": "buyer@example.com", "outcome": "failure" }))
                    .await;
                Ok::<u16, laravel::Error>(response.status().as_u16())
            } else {
                app.command(RELEASE).await.assert_successful();
                Ok::<u16, laravel::Error>(0)
            }
        }),
    )
    .await?;

    // Then: every payment loses to the deadline, the order is expired, and the
    // stock returned exactly once.
    assert_eq!(statuses.iter().filter(|&&status| status == 409).count(), 4);
    assert_eq!(statuses.iter().filter(|&&status| status == 0).count(), 4);
    app.assert_database_has("orders", json!({ "id": order_id, "status": "expired" }))
        .await;
    assert_eq!(Product::find(product_id).await?.unwrap().stock, 5);

    Ok(())
}

#[laravel::test(app = support::race_app)]
async fn a_failed_payment_racing_the_batch_before_the_deadline_releases_stock_once(
    app: Application,
) -> laravel::Result<()> {
    // Given: a pending order still inside its deadline, so the batch cannot act.
    let product = register_product(&app, "Rice", true, 5).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 5).await;
    let order_id = place_order(&app, "buyer@example.com", &[(product_id, 2)]).await;

    // When: failed payments and batch runs race on the order lock.
    let statuses = support::contend(
        "orders",
        order_id,
        4,
        task::map(0..8, 8, async |index| {
            if index % 2 == 0 {
                let response = app
                    .post(payment_url(order_id))
                    .json(json!({ "email": "buyer@example.com", "outcome": "failure" }))
                    .await;
                Ok::<u16, laravel::Error>(response.status().as_u16())
            } else {
                app.command(RELEASE).await.assert_successful();
                Ok::<u16, laravel::Error>(0)
            }
        }),
    )
    .await?;

    // Then: one payment fails the order, the batch does nothing, and the stock
    // returned exactly once.
    assert_eq!(statuses.iter().filter(|&&status| status == 200).count(), 1);
    assert_eq!(statuses.iter().filter(|&&status| status == 409).count(), 3);
    app.assert_database_has("orders", json!({ "id": order_id, "status": "failed" }))
        .await;
    assert_eq!(Product::find(product_id).await?.unwrap().stock, 5);

    Ok(())
}

#[laravel::test(app = support::race_app)]
async fn a_successful_payment_racing_the_batch_after_the_deadline_cannot_confirm(
    app: Application,
) -> laravel::Result<()> {
    // Given: a pending order already past its deadline.
    let product = register_product(&app, "Rice", true, 5).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 5).await;
    let order_id = place_order(&app, "buyer@example.com", &[(product_id, 2)]).await;
    expire_at(order_id, db_now().await?).await?;

    // When: successful payments and batch runs race on the order lock.
    let statuses = support::contend(
        "orders",
        order_id,
        8,
        task::map(0..8, 8, async |index| {
            if index % 2 == 0 {
                let response = app
                    .post(payment_url(order_id))
                    .json(json!({ "email": "buyer@example.com", "outcome": "success" }))
                    .await;
                Ok::<u16, laravel::Error>(response.status().as_u16())
            } else {
                app.command(RELEASE).await.assert_successful();
                Ok(0)
            }
        }),
    )
    .await?;

    // Then: every payment is rejected, the order expires once, and the stock
    // returns exactly once.
    assert_eq!(statuses.iter().filter(|&&status| status == 409).count(), 4);
    assert_eq!(statuses.iter().filter(|&&status| status == 0).count(), 4);
    app.assert_database_has("orders", json!({ "id": order_id, "status": "expired" }))
        .await;
    assert_eq!(Product::find(product_id).await?.unwrap().stock, 5);

    Ok(())
}

#[laravel::test(app = support::race_app)]
async fn a_successful_payment_before_the_deadline_stays_confirmed_and_keeps_the_hold(
    app: Application,
) -> laravel::Result<()> {
    // Given: a pending order still inside its deadline.
    let product = register_product(&app, "Rice", true, 5).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 5).await;
    let order_id = place_order(&app, "buyer@example.com", &[(product_id, 2)]).await;

    // When: successful payments and batch runs race on the order lock.
    let statuses = support::contend(
        "orders",
        order_id,
        4,
        task::map(0..8, 8, async |index| {
            if index % 2 == 0 {
                let response = app
                    .post(payment_url(order_id))
                    .json(json!({ "email": "buyer@example.com", "outcome": "success" }))
                    .await;
                Ok::<u16, laravel::Error>(response.status().as_u16())
            } else {
                app.command(RELEASE).await.assert_successful();
                Ok::<u16, laravel::Error>(0)
            }
        }),
    )
    .await?;

    // Then: one payment confirms, the batch releases nothing, and the stock
    // stays held by the confirmed order.
    assert_eq!(statuses.iter().filter(|&&status| status == 200).count(), 1);
    assert_eq!(statuses.iter().filter(|&&status| status == 409).count(), 3);
    app.assert_database_has("orders", json!({ "id": order_id, "status": "confirmed" }))
        .await;
    assert_eq!(Product::find(product_id).await?.unwrap().stock, 3);

    Ok(())
}

#[laravel::test]
async fn a_deadline_that_has_reached_the_database_clock_expires(app: Application) -> laravel::Result<()> {
    // Given: a pending order whose deadline is the current database timestamp.
    // The database clock cannot be frozen, so it has always reached the deadline
    // by the time the batch locks the row.
    let product = register_product(&app, "Rice", true, 5).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 5).await;
    let order_id = place_order(&app, "buyer@example.com", &[(product_id, 2)]).await;
    expire_at(order_id, db_now().await?).await?;

    // When: the release batch runs.
    app.command(RELEASE)
        .await
        .assert_successful()
        .assert_error_output_contains("Expired 1 of 1");

    // Then: the deadline-inclusive comparison expires the order and restores stock.
    app.assert_database_has("orders", json!({ "id": order_id, "status": "expired" }))
        .await;
    assert_eq!(Product::find(product_id).await?.unwrap().stock, 5);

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

async fn create_expired_orders(count: usize) -> laravel::Result<()> {
    for _ in 0..count {
        create!(Order {
            email: "buyer@example.com",
            status: OrderStatus::Pending,
            expires_at: laravel::now().minus(1.minutes()),
        })
        .await?;
    }

    Ok(())
}

async fn expire_at(order_id: u64, deadline: Timestamp) -> laravel::Result<()> {
    let mut order = Order::find_or_fail(order_id).await?;
    update!(order { expires_at: deadline }).await?;

    Ok(())
}

async fn db_now() -> laravel::Result<Timestamp> {
    let now = db::query!("SELECT clock_timestamp()").scalar::<Timestamp>().await?;

    Ok(now.expect("clock_timestamp() always returns a timestamp"))
}
