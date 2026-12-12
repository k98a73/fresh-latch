use app::models::{Order, OrderItem, OrderStatus, Product};
use laravel::task;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::Value;

const ADMIN_KEY: &str = "catalog-test-key";
const KEY_HEADER: &str = "X-Admin-API-Key";
const ADMIN_PRODUCTS: &str = "/admin/products";
const ORDERS: &str = "/orders";

#[laravel::test]
async fn a_guest_can_check_out_and_hold_stock(app: Application) -> laravel::Result<()> {
    app.freeze_second();
    let product = register_product(&app, "Rice", true, 2).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 3).await;

    let response = app
        .post(ORDERS)
        .json(json!({
            "email": "buyer@example.com",
            "items": [{ "product_id": product_id, "quantity": 1 }]
        }))
        .await;

    response
        .assert_status(201)
        .assert_json_path("status", "pending")
        .assert_json_path("email", "buyer@example.com")
        .assert_json_path("expires_at", laravel::now().plus(15.minutes()).timestamp())
        .assert_json_path("items.0.product_id", product_id)
        .assert_json_path("items.0.quantity", 1)
        .assert_json_path("items.0.unit_price", 500);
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
    let product = register_product(&app, "Rice", true, 2).await;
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
    let product = register_product(&app, "Rice", true, 5).await;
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
    let product = register_product(&app, "Rice", true, 2).await;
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
    let product = register_product(&app, "Rice", true, 2).await;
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
    let off_sale = register_product(&app, "Tea", false, 2).await;
    let off_sale_id = off_sale["id"].as_u64().unwrap();
    add_stock(&app, off_sale_id, 10).await;
    let on_sale = register_product(&app, "Rice", true, 2).await;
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
async fn checkout_rejects_empty_or_missing_items(app: Application) -> laravel::Result<()> {
    let product = register_product(&app, "Rice", true, 2).await;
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
    let product = register_product(&app, "Rice", true, 2).await;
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
    let product = register_product(&app, "Rice", true, 5).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 10).await;

    app.post(ORDERS)
        .json(json!({
            "email": "buyer@example.com",
            "items": [
                { "product_id": product_id, "quantity": 1 },
                { "product_id": product_id, "quantity": 2 }
            ]
        }))
        .await
        .assert_status(422)
        .assert_json_path("message", "The product_id field has a duplicate value.")
        .assert_invalid_messages(&[("items.1.product_id", "The product_id field has a duplicate value.")]);

    app.get("/products")
        .await
        .assert_ok()
        .assert_json_path("0.available_quantity", 10);
    app.assert_database_empty("orders").await;

    Ok(())
}

#[laravel::test]
async fn concurrent_checkouts_never_oversell_the_stock(app: Application) -> laravel::Result<()> {
    let product = register_product(&app, "Rice", true, 2).await;
    let product_id = product["id"].as_u64().unwrap();
    add_stock(&app, product_id, 5).await;

    let statuses = task::map(0..10, 10, async |_| {
        let response = app
            .post(ORDERS)
            .json(json!({
                "email": "buyer@example.com",
                "items": [{ "product_id": product_id, "quantity": 1 }]
            }))
            .await;
        Ok::<u16, laravel::Error>(response.status().as_u16())
    })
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

#[laravel::test]
async fn a_guest_can_look_up_their_order_with_the_matching_email(app: Application) -> laravel::Result<()> {
    // Given: a pending order placed by buyer@example.com holding one unit of Rice.
    app.freeze_second();
    let product = register_product(&app, "Rice", true, 2).await;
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

    // When: the order is fetched with the id and the email given at checkout.
    let response = app.get(format!("/orders/{order_id}?email=buyer@example.com")).await;

    // Then: the order's status, items, and expiry are returned.
    response
        .assert_ok()
        .assert_json_path("id", order_id)
        .assert_json_path("email", "buyer@example.com")
        .assert_json_path("status", "pending")
        .assert_json_path("expires_at", laravel::now().plus(15.minutes()).timestamp())
        .assert_json_count_at("items", 1)
        .assert_json_path("items.0.product_id", product_id)
        .assert_json_path("items.0.quantity", 1)
        .assert_json_path("items.0.unit_price", 500);

    Ok(())
}

#[laravel::test]
async fn order_lookup_returns_not_found_for_a_mismatched_email(app: Application) -> laravel::Result<()> {
    // Given: a pending order placed by buyer@example.com.
    let product = register_product(&app, "Rice", true, 2).await;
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

    // When: the order is fetched with a different email.
    let response = app
        .get(format!("/orders/{order_id}?email=someone-else@example.com"))
        .await;

    // Then: the lookup fails with the same 404 as a missing order.
    response
        .assert_status(404)
        .assert_json_path("message", "Order not found.");

    Ok(())
}

#[laravel::test]
async fn order_lookup_returns_the_same_not_found_for_a_missing_order(app: Application) -> laravel::Result<()> {
    // Given: no order exists at the requested id.
    let product = register_product(&app, "Rice", true, 2).await;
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

    // When: an id that does not exist is fetched with a valid email.
    let response = app
        .get(format!("/orders/{}?email=buyer@example.com", order_id + 100))
        .await;

    // Then: the lookup fails with the same 404 message as a mismatched email.
    response
        .assert_status(404)
        .assert_json_path("message", "Order not found.");

    Ok(())
}

#[laravel::test]
async fn order_lookup_rejects_a_missing_email_parameter(app: Application) -> laravel::Result<()> {
    // Given: a request to the order lookup route without a usable email parameter.
    // When: the email parameter is absent or empty.
    // Then: the request fails with a 400 naming the required email field.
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
    // Given: a request to the order lookup route with an invalid email parameter.
    // When: the email is malformed or longer than 255 characters.
    // Then: the request fails with a 400 naming the email field.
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
    // Given: order ids that cannot name an existing order.
    // When: the id is non-integer, negative, or zero.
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
    // Given: only POST /orders and GET /orders/{order_id} are registered.
    // When: the bare orders path is fetched.
    // Then: no listing endpoint answers; the path exists only for POST.
    app.get(ORDERS).await.assert_status(405);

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
