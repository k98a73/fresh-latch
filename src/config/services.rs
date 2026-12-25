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
