use laravel::http::middleware::{CacheHeaders, Throttle};
use laravel::prelude::*;

use crate::config::services::RateLimit;
use crate::http::handlers::{admin_products, expired_holds, orders, payments, product_stock, products};
use crate::http::middleware::{require_admin_key, require_scheduler_key};

// The public routes are limited per client address. Verification environments may turn the limit off with
// RATE_LIMIT_ENABLED=false so that load tests can reach stock exhaustion and the 409 paths.
pub fn routes(route: &mut Router, rate_limit: &RateLimit) {
    let products = route.get("/products", products::index);
    if rate_limit.enabled {
        products.middleware(Throttle::per_minute(120).bucket("products"));
    }
    let store = route.post("/orders", orders::store);
    if rate_limit.enabled {
        store.middleware(Throttle::per_minute(30).bucket("orders-store"));
    }
    let show = route.get("/orders/{order_id}", orders::show);
    if rate_limit.enabled {
        show.middleware(Throttle::per_minute(60).bucket("orders-show"));
    }
    let payment = route.post("/orders/{order_id}/payment", payments::store);
    if rate_limit.enabled {
        payment.middleware(Throttle::per_minute(30).bucket("payments"));
    }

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
        route.post("/products/{product_id}/stock/reductions", product_stock::reduce);
    });
}
