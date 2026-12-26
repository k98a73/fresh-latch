//! Pure model of the Stock Addition limit in `src/http/handlers/product_stock.rs`.
//!
//! The handler accepts a Stock Addition only when `stock + held + quantity <= i32::MAX`,
//! where `held` is the sum of the quantities of pending orders. The handler checks this
//! with SQL as `stock <= (i32::MAX - quantity) - held`. This function states the same
//! predicate over mathematical integers: every operand is widened to i64, so the sum
//! cannot overflow for any i32 input.
//!
//! This is not linked to the SQL or to the Rust handler. Anneal checks only this function.

/// Returns whether `stock + held + quantity` stays within `i32::MAX`.
pub fn stock_addition_fits(stock: i32, held: i32, quantity: i32) -> bool {
    (stock as i64) + (held as i64) + (quantity as i64) <= 2_147_483_647
}

#[cfg(test)]
mod tests {
    use super::stock_addition_fits;

    #[test]
    fn accepts_sums_up_to_the_maximum() {
        assert!(stock_addition_fits(i32::MAX, 0, 0));
        assert!(stock_addition_fits(i32::MAX - 1, 0, 1));
        assert!(stock_addition_fits(0, i32::MAX - 1, 1));
        assert!(stock_addition_fits(10, 20, 30));
    }

    #[test]
    fn rejects_sums_above_the_maximum() {
        assert!(!stock_addition_fits(i32::MAX - 1, 0, 2));
        assert!(!stock_addition_fits(0, i32::MAX, 1));
        assert!(!stock_addition_fits(i32::MAX, 1, 0));
        assert!(!stock_addition_fits(i32::MAX, i32::MAX, i32::MAX));
    }

    #[test]
    fn does_not_overflow_for_extreme_inputs() {
        assert!(stock_addition_fits(i32::MIN, i32::MIN, i32::MIN));
        assert!(!stock_addition_fits(i32::MAX, i32::MAX, 1));
    }
}
