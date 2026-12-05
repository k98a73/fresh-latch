use laravel::config::Section;
use laravel::http::{Next, Request, Response, middleware};
use subtle::ConstantTimeEq;

use crate::config::services::Admin;

#[middleware]
pub async fn require_admin_key(admin: Section<Admin>, request: Request, next: Next) -> laravel::Result<Response> {
    if let (Some(expected), Some(provided)) = (&admin.api_key, request.header("x-admin-api-key"))
        && !expected.trim().is_empty()
        && bool::from(expected.as_bytes().ct_eq(provided.as_bytes()))
    {
        return Ok(next.run(request).await);
    }

    laravel::abort!(401, "Invalid or missing admin API key.");
}
