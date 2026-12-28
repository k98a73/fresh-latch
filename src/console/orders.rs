use laravel::console::{Console, command};

use crate::actions::expired_holds;

/// Expire pending orders past their hold deadline and release the held stock.
#[command("orders:release-expired-holds")]
pub async fn release_expired_holds(console: &mut Console) -> laravel::Result<()> {
    let report = expired_holds::release_batch().await?;

    console.success(format!(
        "Expired {} of {} pending order(s) past their deadline.",
        report.expired, report.candidates
    ));

    if report.candidates as u64 == expired_holds::RELEASE_BATCH_SIZE {
        console.warn("More expired orders may remain. Run the command again to release them.");
    }

    Ok(())
}
