use laravel::db::Transaction;

/// Orders store the buyer's email trimmed and lowercased, so a lookup matches whatever case the
/// buyer typed. `orders.email` has no unique index, so lowercasing cannot make two orders collide.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("UPDATE orders SET email = lower(btrim(email)) WHERE email <> lower(btrim(email))")
        .statement()
        .await?;

    Ok(())
}
