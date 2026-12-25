use laravel::http::middleware::CacheHeaders;
use laravel::prelude::*;

use crate::http::handlers::{admin_products, expired_holds, orders, payments, product_stock, products};
use crate::http::middleware::{require_admin_key, require_scheduler_key};

pub fn routes(route: &mut Router) {
    route.get("/products", products::index);
    route.post("/orders", orders::store);
    route.get("/orders/{order_id}", orders::show);
    route.post("/orders/{order_id}/payment", payments::store);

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
