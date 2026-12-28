use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

#[derive(Clone, Section)]
pub struct Admin {
    #[env("ADMIN_API_KEY")]
    pub api_key: Option<String>,
}

#[derive(Clone, Section)]
pub struct Scheduler {
    #[env("SCHEDULER_KEY")]
    pub key: Option<String>,
}

/// Whether the public API's per-client rate limits apply. Turn it off only in verification environments (for example k6 load tests), never in production.
#[derive(Clone, Section)]
pub struct RateLimit {
    #[env("RATE_LIMIT_ENABLED", default = true)]
    pub enabled: bool,
}

/// Whether the mock payment endpoint accepts requests. When unset, it is on only in the `local` and `testing` environments.
#[derive(Clone, Section)]
pub struct MockPayment {
    #[env("MOCK_PAYMENT_ENABLED")]
    pub enabled: Option<bool>,
}
