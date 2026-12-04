use laravel::prelude::*;

use crate::http::handlers::{admin_products, product_stock, products};
use crate::http::middleware::require_admin_key;

pub fn routes(route: &mut Router) {
    route.get("/products", products::index);

    route.prefix("/admin").middleware(require_admin_key).group(|route| {
        route.get("/products", admin_products::index);
        route.post("/products", admin_products::store);
        route.post("/products/{product_id}/stock", product_stock::store);
    });
}
