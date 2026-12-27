use laravel::http::middleware::{CacheHeaders, Throttle};
use laravel::prelude::*;

use crate::http::handlers::{admin_products, expired_holds, orders, payments, product_stock, products};
use crate::http::middleware::{require_admin_key, require_scheduler_key};

pub fn routes(route: &mut Router) {
    // Guest routes are throttled per client address. Each bucket has its own count, so one route
    // does not use up another's allowance. The limits leave room for a buyer checking out a few times a minute.
    route
        .get("/products", products::index)
        .middleware(Throttle::per_minute(120).bucket("products"));
    route
        .post("/orders", orders::store)
        .middleware(Throttle::per_minute(30).bucket("orders-store"));
    route
        .get("/orders/{order_id}", orders::show)
        .middleware(Throttle::per_minute(60).bucket("orders-show"));
    route
        .post("/orders/{order_id}/payment", payments::store)
        .middleware(Throttle::per_minute(30).bucket("payments"));

    route
        .prefix("/internal")
        .middleware(require_scheduler_key)
        .group(|route| {
            route.post("/expired-holds/release", expired_holds::store);
        });

    route.prefix("/admin").middleware(require_admin_key).group(|route| {
        route
            .get("/products", admin_products::index)
            .middleware(CacheHeaders::new().no_store());
        route.post("/products", admin_products::store);
        route.post("/products/{product_id}/stock", product_stock::store);
    });
}
