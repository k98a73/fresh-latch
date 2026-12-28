// Tests may unwrap/expect: a panic is how a failing test reports itself. Production code is not exempt.
#![allow(clippy::unwrap_used, clippy::expect_used)]
mod support;

use app::models::{Order, OrderItem, OrderStatus, Product};
use laravel::db;
use laravel::task;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::Value;

const ADMIN_KEY: &str = "catalog-test-key";
const KEY_HEADER: &str = "X-Admin-API-Key";
const ADMIN_PRODUCTS: &str = "/admin/products";
const ORDERS: &str = "/orders";
const INITIAL_STOCK: i32 = 4;

#[laravel::test]
async fn a_guest_can_check_out_and_hold_stock(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let product = register_product(&app, "Rice", 500, true, 2).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 3).await;

    let before = db_now().await?;
    let response = app
        .post(ORDERS)
        .json(json!({
            "email": "buyer@example.com",
            "items": [{ "product_id": product_id, "quantity": 1 }]
        }))
        .await;
    let after = db_now().await?;

    response
        .assert_status(201)
        .assert_json_path("status", "pending")
        .assert_json_path("email", "buyer@example.com")
        .assert_json_path("items.0.product_id", product_id)
        .assert_json_path("items.0.quantity", 1)
        .assert_json_path("items.0.unit_price", 500);
    assert_deadline_within_fifteen_minutes(&response.json(), before, after);
    let order_id = response.json()["id"].as_u64().unwrap();

    app.assert_database_has(
        "orders",
        json!({
            "id": order_id,
            "email": "buyer@example.com",
            "status": "pending",
        }),
    )
    .await;
    app.assert_database_has(
        "order_items",
        json!({
            "order_id": order_id,
            "product_id": product_id,
            "quantity": 1,
            "unit_price": 500,
        }),
    )
    .await;
    app.get("/products")
        .await
        .assert_ok()
        .assert_json_path("0.available_quantity", 2);

    Ok(())
}

#[laravel::test]
async fn a_guest_can_order_up_to_the_per_order_limit_and_empty_the_stock(app: Application) -> laravel::Result<()> {
    let product = register_product(&app, "Rice", 500, true, 2).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 2).await;

    app.post(ORDERS)
        .json(json!({
            "email": "buyer@example.com",
            "items": [{ "product_id": product_id, "quantity": 2 }]
        }))
        .await
        .assert_status(201)
        .assert_json_path("items.0.quantity", 2);

    app.get("/products")
        .await
        .assert_ok()
        .assert_json_path("0.available_quantity", 0);

    Ok(())
}

#[laravel::test]
async fn checkout_fails_with_conflict_when_stock_is_insufficient(app: Application) -> laravel::Result<()> {
    let product = register_product(&app, "Rice", 500, true, 5).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 3).await;

    for quantity in [4, 5] {
        app.post(ORDERS)
            .json(json!({
                "email": "buyer@example.com",
                "items": [{ "product_id": product_id, "quantity": quantity }]
            }))
            .await
            .assert_status(409)
            .assert_json_path("message", format!("Insufficient stock for product {product_id}."));
    }

    app.get("/products")
        .await
        .assert_ok()
        .assert_json_path("0.available_quantity", 3);
    app.assert_database_empty("orders").await;
    app.assert_database_empty("order_items").await;

    Ok(())
}

#[laravel::test]
async fn checkout_rejects_invalid_quantities(app: Application) -> laravel::Result<()> {
    let product = register_product(&app, "Rice", 500, true, 2).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 10).await;

    for (quantity, field, message) in [
        (
            json!(0),
            "items.0.quantity",
            "The items.0.quantity field must be at least 1.",
        ),
        (
            json!(-1),
            "items.0.quantity",
            "The items.0.quantity field must be at least 1.",
        ),
        (
            json!(3),
            "items.0.quantity",
            "The quantity field must not be greater than 2.",
        ),
        (
            json!(i64::from(i32::MAX) + 1),
            "items.0.quantity",
            "The items.0.quantity field must be between -2147483648 and 2147483647.",
        ),
        (
            json!("two"),
            "items.0.quantity",
            "The items.0.quantity field must be an integer.",
        ),
    ] {
        app.post(ORDERS)
            .json(json!({
                "email": "buyer@example.com",
                "items": [{ "product_id": product_id, "quantity": quantity }]
            }))
            .await
            .assert_status(422)
            .assert_json_path("message", message)
            .assert_invalid_messages(&[(field, message)]);
    }

    app.get("/products")
        .await
        .assert_ok()
        .assert_json_path("0.available_quantity", 10);
    app.assert_database_empty("orders").await;

    Ok(())
}

#[laravel::test]
async fn checkout_rejects_a_missing_or_malformed_email(app: Application) -> laravel::Result<()> {
    let product = register_product(&app, "Rice", 500, true, 2).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 10).await;

    for (email, message) in [
        (json!("not-an-email"), "The email field must be a valid email address."),
        (
            json!("missing-at.example.com"),
            "The email field must be a valid email address.",
        ),
        (json!(""), "The email field is required."),
        (Value::Null, "The email field is required."),
        (json!(5), "The email field must be a string."),
    ] {
        app.post(ORDERS)
            .json(json!({
                "email": email,
                "items": [{ "product_id": product_id, "quantity": 1 }]
            }))
            .await
            .assert_status(422)
            .assert_json_path("message", message)
            .assert_invalid_messages(&[("email", message)]);
    }

    app.post(ORDERS)
        .json(json!({ "items": [{ "product_id": product_id, "quantity": 1 }] }))
        .await
        .assert_status(422)
        .assert_json_path("message", "The email field is required.")
        .assert_invalid_messages(&[("email", "The email field is required.")]);

    app.post(ORDERS)
        .json(json!({
            "email": format!("{}@example.com", "a".repeat(250)),
            "items": [{ "product_id": product_id, "quantity": 1 }]
        }))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("email", "must not be greater than 255 characters")]);

    app.assert_database_empty("orders").await;

    Ok(())
}

#[laravel::test]
async fn checkout_rejects_unknown_or_off_sale_products(app: Application) -> laravel::Result<()> {
    let off_sale = register_product(&app, "Tea", 500, false, 2).await;
    let off_sale_id = off_sale["id"].as_u64().unwrap();
    add_stock(&app, off_sale_id, 10).await;
    let on_sale = register_product(&app, "Rice", 500, true, 2).await;
    let on_sale_id = on_sale["id"].as_u64().unwrap();
    add_stock(&app, on_sale_id, 10).await;

    for product_id in [off_sale_id, on_sale_id + 100] {
        let field = "items.0.product_id";
        let message = format!("The selected {field} is invalid.");
        app.post(ORDERS)
            .json(json!({
                "email": "buyer@example.com",
                "items": [{ "product_id": product_id, "quantity": 1 }]
            }))
            .await
            .assert_status(422)
            .assert_json_path("message", &message)
            .assert_invalid_messages(&[(field, &message)]);
    }

    app.assert_database_empty("orders").await;

    Ok(())
}

#[laravel::test]
async fn checkout_rejects_a_product_id_beyond_the_stored_range(app: Application) -> laravel::Result<()> {
    // Given: a product id above i64::MAX, which no stored product can have.
    // When: an order asks for it.
    // Then: the order is rejected as an invalid product, not with a server error, and nothing is stored.
    app.post(ORDERS)
        .json(json!({
            "email": "buyer@example.com",
            "items": [{ "product_id": 9_223_372_036_854_775_808_u64, "quantity": 1 }]
        }))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("items.0.product_id", "The selected items.0.product_id is invalid.")]);

    app.assert_database_empty("orders").await;

    Ok(())
}

#[laravel::test]
async fn checkout_rejects_empty_or_missing_items(app: Application) -> laravel::Result<()> {
    let product = register_product(&app, "Rice", 500, true, 2).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 10).await;

    for (items, field, message) in [
        (json!([]), "items", "The items field is required."),
        (Value::Null, "items", "The items field is required."),
        (json!("one"), "items", "The items field must be an array."),
        (json!([5]), "items.0", "The items.0 field must be an array."),
    ] {
        app.post(ORDERS)
            .json(json!({ "email": "buyer@example.com", "items": items }))
            .await
            .assert_status(422)
            .assert_json_path("message", message)
            .assert_invalid_messages(&[(field, message)]);
    }

    app.post(ORDERS)
        .json(json!({ "email": "buyer@example.com" }))
        .await
        .assert_status(422)
        .assert_json_path("message", "The items field is required.")
        .assert_invalid_messages(&[("items", "The items field is required.")]);

    app.assert_database_empty("orders").await;

    Ok(())
}

#[laravel::test]
async fn checkout_rejects_more_than_50_items(app: Application) -> laravel::Result<()> {
    let items = Value::Array(vec![json!({ "product_id": 1, "quantity": 1 }); 51]);

    app.post(ORDERS)
        .json(json!({ "email": "buyer@example.com", "items": items }))
        .await
        .assert_status(422)
        .assert_json_path("message", "The items field must not have more than 50 items.")
        .assert_invalid_messages(&[("items", "The items field must not have more than 50 items.")]);

    app.assert_database_empty("orders").await;

    Ok(())
}

#[laravel::test]
async fn checkout_rejects_items_with_missing_or_wrong_typed_fields(app: Application) -> laravel::Result<()> {
    let product = register_product(&app, "Rice", 500, true, 2).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 10).await;

    for (item, field, message) in [
        (
            json!({ "quantity": 1 }),
            "items.0.product_id",
            "The items.0.product_id field is required.",
        ),
        (
            json!({ "product_id": product_id }),
            "items.0.quantity",
            "The items.0.quantity field is required.",
        ),
        (
            json!({ "product_id": -1, "quantity": 1 }),
            "items.0.product_id",
            "The items.0.product_id field must be between 0 and 18446744073709551615.",
        ),
        (
            json!({ "product_id": product_id, "quantity": 1.5 }),
            "items.0.quantity",
            "The items.0.quantity field must be an integer.",
        ),
    ] {
        app.post(ORDERS)
            .json(json!({ "email": "buyer@example.com", "items": [item] }))
            .await
            .assert_status(422)
            .assert_json_path("message", message)
            .assert_invalid_messages(&[(field, message)]);
    }

    app.assert_database_empty("orders").await;

    Ok(())
}

#[laravel::test]
async fn checkout_rejects_duplicate_product_ids(app: Application) -> laravel::Result<()> {
    // Given: a product whose two requested lines of 3 each would together exceed its limit of 5.
    let product = register_product(&app, "Rice", 500, true, 5).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 10).await;

    // When: the same product_id appears on two lines.
    app.post(ORDERS)
        .json(json!({
            "email": "buyer@example.com",
            "items": [
                { "product_id": product_id, "quantity": 3 },
                { "product_id": product_id, "quantity": 3 }
            ]
        }))
        .await
        .assert_status(422)
        .assert_json_path("message", "The product_id field has a duplicate value.")
        .assert_invalid_messages(&[("items.1.product_id", "The product_id field has a duplicate value.")]);

    // Then: no order is created and the stock is untouched.
    app.get("/products")
        .await
        .assert_ok()
        .assert_json_path("0.available_quantity", 10);
    app.assert_database_empty("orders").await;
    app.assert_database_empty("order_items").await;

    Ok(())
}

#[laravel::test]
async fn a_guest_can_check_out_multiple_products_in_one_order(app: Application) -> laravel::Result<()> {
    // Given: three on-sale products with enough stock for the requested quantities.
    let rice = register_product(&app, "Rice", 500, true, 5).await;
    let rice_id = rice["id"].as_u64().unwrap();
    add_stock(&app, rice_id, 10).await;
    let tea = register_product(&app, "Tea", 800, true, 5).await;
    let tea_id = tea["id"].as_u64().unwrap();
    add_stock(&app, tea_id, 10).await;
    let miso = register_product(&app, "Miso", 300, true, 5).await;
    let miso_id = miso["id"].as_u64().unwrap();
    add_stock(&app, miso_id, 10).await;

    // When: the items arrive out of product_id order.
    let response = app
        .post(ORDERS)
        .json(json!({
            "email": "buyer@example.com",
            "items": [
                { "product_id": miso_id, "quantity": 3 },
                { "product_id": rice_id, "quantity": 1 },
                { "product_id": tea_id, "quantity": 2 }
            ]
        }))
        .await;

    // Then: every product is held and the items come back in ascending product_id order.
    response
        .assert_status(201)
        .assert_json_path("status", "pending")
        .assert_json_count_at("items", 3)
        .assert_json_path("items.0.product_id", rice_id)
        .assert_json_path("items.0.quantity", 1)
        .assert_json_path("items.0.unit_price", 500)
        .assert_json_path("items.1.product_id", tea_id)
        .assert_json_path("items.1.quantity", 2)
        .assert_json_path("items.1.unit_price", 800)
        .assert_json_path("items.2.product_id", miso_id)
        .assert_json_path("items.2.quantity", 3)
        .assert_json_path("items.2.unit_price", 300);
    let order_id = response.json()["id"].as_u64().unwrap();

    for product_id in [rice_id, tea_id, miso_id] {
        app.assert_database_has("order_items", json!({ "order_id": order_id, "product_id": product_id }))
            .await;
    }
    assert_eq!(9, Product::find(rice_id).await?.unwrap().stock);
    assert_eq!(8, Product::find(tea_id).await?.unwrap().stock);
    assert_eq!(7, Product::find(miso_id).await?.unwrap().stock);

    Ok(())
}

#[laravel::test]
async fn a_guest_can_order_multiple_products_up_to_each_per_order_limit(app: Application) -> laravel::Result<()> {
    // Given: two on-sale products whose stock equals their per-order limit.
    let rice = register_product(&app, "Rice", 500, true, 2).await;
    let rice_id = rice["id"].as_u64().unwrap();
    add_stock(&app, rice_id, 2).await;
    let tea = register_product(&app, "Tea", 500, true, 2).await;
    let tea_id = tea["id"].as_u64().unwrap();
    add_stock(&app, tea_id, 2).await;

    // When: the order takes the maximum allowed quantity of each product.
    app.post(ORDERS)
        .json(json!({
            "email": "buyer@example.com",
            "items": [
                { "product_id": rice_id, "quantity": 2 },
                { "product_id": tea_id, "quantity": 2 }
            ]
        }))
        .await
        .assert_status(201)
        .assert_json_count_at("items", 2);

    // Then: both stocks are emptied.
    assert_eq!(0, Product::find(rice_id).await?.unwrap().stock);
    assert_eq!(0, Product::find(tea_id).await?.unwrap().stock);

    Ok(())
}

#[laravel::test]
async fn checkout_rolls_back_every_hold_when_a_later_product_is_short(app: Application) -> laravel::Result<()> {
    // Given: the lower-id product has enough stock but the higher-id product does not.
    let rice = register_product(&app, "Rice", 500, true, 5).await;
    let rice_id = rice["id"].as_u64().unwrap();
    add_stock(&app, rice_id, 5).await;
    let tea = register_product(&app, "Tea", 500, true, 5).await;
    let tea_id = tea["id"].as_u64().unwrap();
    add_stock(&app, tea_id, 1).await;

    // When: the order needs more of the later product than remains.
    app.post(ORDERS)
        .json(json!({
            "email": "buyer@example.com",
            "items": [
                { "product_id": rice_id, "quantity": 1 },
                { "product_id": tea_id, "quantity": 3 }
            ]
        }))
        .await
        .assert_status(409)
        .assert_json_path("message", format!("Insufficient stock for product {tea_id}."));

    // Then: no order exists and both stocks are untouched by the rolled-back holds.
    app.assert_database_empty("orders").await;
    app.assert_database_empty("order_items").await;
    assert_eq!(5, Product::find(rice_id).await?.unwrap().stock);
    assert_eq!(1, Product::find(tea_id).await?.unwrap().stock);

    Ok(())
}

#[laravel::test]
async fn checkout_rejects_items_mixing_valid_and_invalid_products(app: Application) -> laravel::Result<()> {
    // Given: an on-sale product, an off-sale product, and a limited on-sale product.
    let rice = register_product(&app, "Rice", 500, true, 2).await;
    let rice_id = rice["id"].as_u64().unwrap();
    add_stock(&app, rice_id, 10).await;
    let tea = register_product(&app, "Tea", 500, false, 2).await;
    let tea_id = tea["id"].as_u64().unwrap();
    add_stock(&app, tea_id, 10).await;
    let miso = register_product(&app, "Miso", 500, true, 2).await;
    let miso_id = miso["id"].as_u64().unwrap();
    add_stock(&app, miso_id, 10).await;
    let missing_id = miso_id + 100;

    // When: a valid first line is paired with an invalid second line.
    for (item, field, message) in [
        (
            json!({ "product_id": missing_id, "quantity": 1 }),
            "items.1.product_id",
            "The selected items.1.product_id is invalid.",
        ),
        (
            json!({ "product_id": tea_id, "quantity": 1 }),
            "items.1.product_id",
            "The selected items.1.product_id is invalid.",
        ),
        (
            json!({ "product_id": miso_id, "quantity": 3 }),
            "items.1.quantity",
            "The quantity field must not be greater than 2.",
        ),
    ] {
        app.post(ORDERS)
            .json(json!({
                "email": "buyer@example.com",
                "items": [
                    { "product_id": rice_id, "quantity": 1 },
                    item
                ]
            }))
            .await
            .assert_status(422)
            .assert_json_path("message", message)
            .assert_invalid_messages(&[(field, message)]);
    }

    // Then: no order is created and no stock moved for any product.
    app.assert_database_empty("orders").await;
    app.assert_database_empty("order_items").await;
    assert_eq!(10, Product::find(rice_id).await?.unwrap().stock);
    assert_eq!(10, Product::find(tea_id).await?.unwrap().stock);
    assert_eq!(10, Product::find(miso_id).await?.unwrap().stock);

    Ok(())
}

#[laravel::test(app = support::race_app)]
async fn concurrent_checkouts_never_oversell_the_stock(app: Application) -> laravel::Result<()> {
    let product = register_product(&app, "Rice", 500, true, 2).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 5).await;

    let statuses = support::contend(
        "products",
        product_id,
        10,
        task::map(0..10, 10, async |_| {
            let response = app
                .post(ORDERS)
                .json(json!({
                    "email": "buyer@example.com",
                    "items": [{ "product_id": product_id, "quantity": 1 }]
                }))
                .await;
            Ok::<u16, laravel::Error>(response.status().as_u16())
        }),
    )
    .await?;

    let created = statuses.iter().filter(|&&status| status == 201).count();
    let conflicts = statuses.iter().filter(|&&status| status == 409).count();
    assert_eq!(created, 5);
    assert_eq!(conflicts, 5);

    let product = Product::find(product_id).await?.unwrap();
    assert!(product.stock >= 0);
    let held: Option<i64> = OrderItem::query()
        .join("orders", OrderItem::order_id.eq(Order::id))
        .filter(Order::status.is_in([OrderStatus::Pending, OrderStatus::Confirmed]))
        .sum(OrderItem::quantity)
        .await?;
    assert_eq!(i64::from(5), i64::from(product.stock) + held.unwrap_or(0));

    app.assert_database_count("orders", 5).await;

    Ok(())
}

#[laravel::test(app = support::race_app)]
async fn concurrent_multi_product_checkouts_never_oversell_or_partially_hold(app: Application) -> laravel::Result<()> {
    // Given: three on-sale products each holding four units.
    let mut product_ids = Vec::new();
    for name in ["Rice", "Tea", "Miso"] {
        let product = register_product(&app, name, 500, true, 2).await;
        let product_id = product["id"].as_u64().unwrap();
        add_stock(&app, product_id, INITIAL_STOCK).await;
        product_ids.push(product_id);
    }

    // When: ten buyers race to check out one unit of every product at once.
    let statuses = support::contend(
        "products",
        product_ids[0],
        10,
        task::map(0..10, 10, async |_| {
            let response = app
                .post(ORDERS)
                .json(json!({
                    "email": "buyer@example.com",
                    "items": [
                        { "product_id": product_ids[0], "quantity": 1 },
                        { "product_id": product_ids[1], "quantity": 1 },
                        { "product_id": product_ids[2], "quantity": 1 }
                    ]
                }))
                .await;
            Ok::<u16, laravel::Error>(response.status().as_u16())
        }),
    )
    .await?;

    // Then: four orders win the whole basket; the rest conflict and hold nothing.
    let created = statuses.iter().filter(|&&status| status == 201).count();
    let conflicts = statuses.iter().filter(|&&status| status == 409).count();
    assert_eq!(created, 4);
    assert_eq!(conflicts, 6);

    app.assert_database_count("orders", 4).await;
    app.assert_database_count("order_items", 12).await;
    for product_id in &product_ids {
        let product = Product::find(*product_id).await?.unwrap();
        assert!(product.stock >= 0);
        let held: Option<i64> = OrderItem::query()
            .join("orders", OrderItem::order_id.eq(Order::id))
            .filter(Order::status.is_in([OrderStatus::Pending, OrderStatus::Confirmed]))
            .filter(OrderItem::product_id.eq(*product_id))
            .sum(OrderItem::quantity)
            .await?;
        assert_eq!(i64::from(INITIAL_STOCK), i64::from(product.stock) + held.unwrap_or(0));
    }

    Ok(())
}

#[laravel::test]
async fn a_guest_can_look_up_their_order_with_the_matching_email(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let product = register_product(&app, "Rice", 500, true, 2).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 3).await;
    let before = db_now().await?;
    let order = app
        .post(ORDERS)
        .json(json!({
            "email": "buyer@example.com",
            "items": [{ "product_id": product_id, "quantity": 1 }]
        }))
        .await
        .assert_status(201)
        .json();
    let after = db_now().await?;
    let order_id = order["id"].as_u64().unwrap();
    assert_deadline_within_fifteen_minutes(&order, before, after);

    let response = app.get(format!("/orders/{order_id}?email=buyer@example.com")).await;

    response
        .assert_ok()
        .assert_json_path("id", order_id)
        .assert_json_path("email", "buyer@example.com")
        .assert_json_path("status", "pending")
        .assert_json_count_at("items", 1)
        .assert_json_path("items.0.product_id", product_id)
        .assert_json_path("items.0.quantity", 1)
        .assert_json_path("items.0.unit_price", 500);

    Ok(())
}

// Given: an order placed with a mixed-case email that has surrounding spaces
// When:  the order is looked up with a differently cased form of the same address
// Then:  the lookup succeeds, the stored and returned email are normalized, and a different address still gets 404
#[laravel::test]
async fn order_emails_are_matched_regardless_of_case_and_surrounding_spaces(app: Application) -> laravel::Result<()> {
    let product = register_product(&app, "Rice", 500, true, 2).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 3).await;

    let order = app
        .post(ORDERS)
        .json(json!({
            "email": "  Buyer@Example.COM ",
            "items": [{ "product_id": product_id, "quantity": 1 }]
        }))
        .await
        .assert_status(201)
        .json();
    let order_id = order["id"].as_u64().unwrap();
    assert_eq!(order["email"], "buyer@example.com");

    app.assert_database_has("orders", json!({ "id": order_id, "email": "buyer@example.com" }))
        .await;

    app.get(format!("/orders/{order_id}?email=BUYER@example.com"))
        .await
        .assert_ok()
        .assert_json_path("email", "buyer@example.com");

    app.get(format!("/orders/{order_id}?email=other@example.com"))
        .await
        .assert_status(404);

    Ok(())
}

#[laravel::test]
async fn order_lookup_returns_not_found_for_a_mismatched_email(app: Application) -> laravel::Result<()> {
    let product = register_product(&app, "Rice", 500, true, 2).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 3).await;
    let order = app
        .post(ORDERS)
        .json(json!({
            "email": "buyer@example.com",
            "items": [{ "product_id": product_id, "quantity": 1 }]
        }))
        .await
        .assert_status(201)
        .json();
    let order_id = order["id"].as_u64().unwrap();

    let response = app
        .get(format!("/orders/{order_id}?email=someone-else@example.com"))
        .await;

    response
        .assert_status(404)
        .assert_json_path("message", "Order not found.");

    Ok(())
}

#[laravel::test]
async fn order_lookup_returns_the_same_not_found_for_a_missing_order(app: Application) -> laravel::Result<()> {
    let product = register_product(&app, "Rice", 500, true, 2).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 3).await;
    let order = app
        .post(ORDERS)
        .json(json!({
            "email": "buyer@example.com",
            "items": [{ "product_id": product_id, "quantity": 1 }]
        }))
        .await
        .assert_status(201)
        .json();
    let order_id = order["id"].as_u64().unwrap();

    let response = app
        .get(format!("/orders/{}?email=buyer@example.com", order_id + 100))
        .await;

    response
        .assert_status(404)
        .assert_json_path("message", "Order not found.");

    Ok(())
}

#[laravel::test]
async fn order_lookup_rejects_a_missing_email_parameter(app: Application) -> laravel::Result<()> {
    for uri in ["/orders/1", "/orders/1?email="] {
        app.get(uri)
            .await
            .assert_status(400)
            .assert_json_path("message", "The email field is required.")
            .assert_invalid_messages(&[("email", "The email field is required.")]);
    }

    Ok(())
}

#[laravel::test]
async fn order_lookup_rejects_a_malformed_or_too_long_email(app: Application) -> laravel::Result<()> {
    for (email, message) in [
        ("not-an-email", "The email field must be a valid email address."),
        (
            "missing-at.example.com",
            "The email field must be a valid email address.",
        ),
    ] {
        app.get(format!("/orders/1?email={email}"))
            .await
            .assert_status(400)
            .assert_json_path("message", message)
            .assert_invalid_messages(&[("email", message)]);
    }

    let too_long = format!("{}@example.com", "a".repeat(250));
    app.get(format!("/orders/1?email={too_long}"))
        .await
        .assert_status(400)
        .assert_invalid_messages(&[("email", "must not be greater than 255 characters")]);

    Ok(())
}

#[laravel::test]
async fn order_lookup_returns_not_found_for_an_unparseable_or_out_of_range_id(app: Application) -> laravel::Result<()> {
    // Then: the request is a 404; "abc" never reaches the handler while -1 and 0 do.
    for (id, message) in [
        ("abc", "Not Found"),
        ("-1", "Order not found."),
        ("0", "Order not found."),
    ] {
        app.get(format!("/orders/{id}?email=buyer@example.com"))
            .await
            .assert_status(404)
            .assert_json_path("message", message);
    }

    Ok(())
}

#[laravel::test]
async fn orders_have_no_listing_endpoint(app: Application) -> laravel::Result<()> {
    app.get(ORDERS).await.assert_status(405);

    Ok(())
}

/// Reads the database clock. The order deadline is computed from this clock, not from the application's.
async fn db_now() -> laravel::Result<Timestamp> {
    let now = db::query!("SELECT clock_timestamp()").scalar::<Timestamp>().await?;

    Ok(now.expect("clock_timestamp() always returns a timestamp"))
}

/// The deadline is the database clock at checkout, truncated to the second, plus 15 minutes. It must
/// therefore fall between the clock read before the request and the clock read after it, plus or minus
/// 2 seconds to absorb the truncation.
fn assert_deadline_within_fifteen_minutes(body: &Value, before: Timestamp, after: Timestamp) {
    const FIFTEEN_MINUTES: i64 = 15 * 60;
    const MARGIN: i64 = 2;

    let expires_at: Timestamp = body["expires_at"]
        .as_str()
        .expect("expires_at is an RFC 3339 string")
        .parse()
        .expect("expires_at parses as an RFC 3339 timestamp");
    let expires_at = expires_at.as_second();
    let earliest = before.as_second() + FIFTEEN_MINUTES - MARGIN;
    let latest = after.as_second() + FIFTEEN_MINUTES + MARGIN;
    assert!(
        (earliest..=latest).contains(&expires_at),
        "expires_at {expires_at} is outside {earliest}..={latest}"
    );
}

async fn register_product(app: &Application, name: &str, price: i32, on_sale: bool, per_order_limit: i32) -> Value {
    app.post(ADMIN_PRODUCTS)
        .header(KEY_HEADER, ADMIN_KEY)
        .json(json!({ "name": name, "price": price, "per_order_limit": per_order_limit, "on_sale": on_sale }))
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
