use laravel::prelude::*;
use serde::Serialize;

use crate::actions::expired_holds;

#[derive(Serialize)]
pub struct ReleasedHolds {
    candidates: usize,
    expired: usize,
}

pub async fn store() -> laravel::Result<Json<ReleasedHolds>> {
    let report = expired_holds::release_all().await?;

    tracing::info!(
        candidates = report.candidates,
        expired = report.expired,
        "Released expired holds."
    );

    Ok(Json(ReleasedHolds {
        candidates: report.candidates,
        expired: report.expired,
    }))
}
