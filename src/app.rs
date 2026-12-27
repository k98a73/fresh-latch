use laravel::Application;
use laravel::foundation::ApplicationBuilder;

use crate::routes;

laravel::db::migrations!(fn migrations = "database/migrations");

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_config(|config, env| {
            // Rate limits count in the default cache store. Cloud Run runs several instances, and an
            // in-memory store would give each instance its own count, so default to the shared database store.
            if env.get::<String>("CACHE_STORE").is_none() {
                config.cache.default = "database".to_owned();
            }
        })
        .with_middleware(|middleware, _| {
            // Cloud Run's front end is the only proxy. Trusting it lets the rate limit see each client's address
            // instead of the front end's, which every guest would otherwise share.
            middleware.trust_proxies(["*"]);
        })
        .with_routing(|routing, _| {
            routing
                .api(routes::api::routes)
                .api(routes::catalog::routes)
                .api_prefix("")
                .health("/up");
        })
}

pub fn create() -> Application {
    configure().create()
}
