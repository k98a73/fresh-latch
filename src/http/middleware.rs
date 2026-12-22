use laravel::config::Section;
use laravel::http::{Next, Request, Response, middleware};
use subtle::ConstantTimeEq;

use crate::config::services::{Admin, Scheduler};

#[middleware]
pub async fn require_admin_key(admin: Section<Admin>, request: Request, next: Next) -> laravel::Result<Response> {
    if key_matches(&admin.api_key, request.header("x-admin-api-key")) {
        return Ok(next.run(request).await);
    }

    laravel::abort!(401, "Invalid or missing admin API key.");
}

#[middleware]
pub async fn require_scheduler_key(
    scheduler: Section<Scheduler>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    if key_matches(&scheduler.key, request.header("x-scheduler-key")) {
        return Ok(next.run(request).await);
    }

    laravel::abort!(401, "Invalid or missing scheduler key.");
}

fn key_matches(expected: &Option<String>, provided: Option<&str>) -> bool {
    matches!(
        (expected, provided),
        (Some(expected), Some(provided))
            if !expected.trim().is_empty() && bool::from(expected.as_bytes().ct_eq(provided.as_bytes()))
    )
}
