use laravel::config::Section;
use laravel::http::{Next, Request, Response, middleware};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;

use crate::config::services::{Admin, Scheduler};

#[middleware]
pub async fn require_admin_key(
    admin: Section<Admin>,
    scheduler: Section<Scheduler>,
    request: Request,
    next: Next,
) -> laravel::Result<Response> {
    let provided = request.header("x-admin-api-key");

    // The scheduler key must never open the admin API, even when the two keys are configured to the same value.
    if key_matches(&scheduler.key, provided) {
        laravel::abort!(401, "Invalid or missing admin API key.");
    }

    if key_matches(&admin.api_key, provided) {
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
    let (Some(expected), Some(provided)) = (expected, provided) else {
        return false;
    };

    // A trailing newline in a secret would otherwise make the key unmatchable.
    let expected = expected.trim();
    if expected.is_empty() {
        return false;
    }

    // Compare fixed-length digests so the comparison does not reveal the key's length.
    bool::from(
        Sha256::digest(expected)
            .as_slice()
            .ct_eq(Sha256::digest(provided).as_slice()),
    )
}
