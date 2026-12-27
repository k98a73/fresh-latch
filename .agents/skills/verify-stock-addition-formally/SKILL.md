---
name: verify-stock-addition-formally
description: Model-check concurrent fresh-latch Stock Addition at the PostgreSQL integer limit. Use when changing POST /admin/products/{product_id}/stock, the products.stock column or type, the stock limit predicate, or the database update semantics.
---

# Verify Stock Addition formally

For an existing Product, two valid concurrent Stock Additions must finish without asking PostgreSQL to store a quantity above `i32::MAX`, and a held unit must always fit when it is released. At the limit, the API should reject the extra addition with HTTP 409 so an admin can distinguish a stock conflict from a server error.

## Run the model

Use Java 25 and the [TLA+ tools 1.7.4 release jar](https://github.com/tlaplus/tlaplus/releases/download/v1.7.4/tla2tools.jar). Set `TLA2TOOLS` to its absolute path and put Java on `PATH` or set `JAVA` to the absolute path of its executable. From the repository root, run:

```sh
bash .agents/skills/verify-stock-addition-formally/scripts/check.sh
```

The script verifies the jar checksum, runs TLC in a scratch directory, and returns its exit status. A clean run checks `NoDatabaseOverflow` and `ReleaseFits` in [the model](scripts/StockAddition.tla) and reports 25 distinct states. Use [statechart](../../../.claude/skills/statechart/SKILL.md) to interpret the result. Copy [the model](scripts/StockAddition.tla) and [the TLC configuration](scripts/StockAddition.cfg) to a scratch directory and use [the stock view](scripts/stock-view.mjs) to label steps in the chart.

## Coverage and sync

Last synced to commit `345d628` (ft/k98-73-deepsec HEAD). The previous sync commit `a6c4de1` (docs: コメントを整理) is not reachable from any branch in this clone, although its object is still present; the diff was taken from `a6c4de1..345d628`. Since then, the covered code changed in these ways, and the model's state transitions did not change:

- `product_stock::store` accepts an `Idempotency-Key`. A replay with the same key and quantity returns HTTP 204 without changing `stock`, and the key is recorded in the same transaction as the increment. The lock still comes first, so the limit predicate is unchanged. The model has no keys and abstracts retries away.
- `expired_holds::release_all` repeats `release_batch` (at most 100 orders per batch) until no candidates remain. Each order is released in its own transaction through the unchanged `release_held_stock`, so the model's `Release` still describes one order's hold.
- `payments::store` queues the confirmation mail and returns 403 when mock payment is disabled. Neither touches `stock` or `held`.
- `orders::store` takes its deadline from the database clock, and maps product IDs above `i64::MAX` to a validation error. `Checkout` still moves one unit from `stock` to `held` under the same `stock >= Quantity` guard.
- `routes/catalog.rs` adds rate limits to public routes only.
- `tests/products.rs` adds idempotency tests. The two companion tests named below still exist under the same names.

The hold-aware limit, the expired-hold batch release, and the payment failure release (both reuse `release_held_stock`) are covered by the current model. Check any change to the locked Laravel for Rust version or PostgreSQL transaction isolation, and any change to the idempotency replay that starts to write `stock` or `held`, against this model.

| Code | Model |
| --- | --- |
| `src/routes/catalog.rs`, `routes` | The Stock Addition endpoint dispatches to `product_stock::store`. |
| `src/http/handlers/product_stock.rs`, `StockAddition` and `store` | Positive validated quantity. `AddStock` represents one transaction that locks the Product row, then runs one conditional SQL increment counting pending holds. `Added` represents one updated row and HTTP 204. `Conflict` represents zero updated rows for an existing Product and HTTP 409. |
| `src/http/handlers/orders.rs`, `store` | `Checkout` moves one unit from `stock` to `held`. |
| `src/actions/expired_holds.rs`, `release_held_stock`; `src/http/handlers/expired_holds.rs`, `store` (`POST /internal/expired-holds/release`, behind `require_scheduler_key`); `src/http/handlers/payments.rs`, `store` (Failure outcome) | `Release` moves held units back to `stock`. The expired-hold batch (via the console command or the scheduler endpoint) and a failed payment reach it. |
| `src/models/product.rs`, `Product::stock`; `database/migrations/0001_01_01_000003_create_products_table.rs`, `migrate` | `Stock` is a nonnegative PostgreSQL `integer` with a signed 32-bit maximum. `DatabaseOverflow` represents a rejected SQL statement with no stock change. |
| `tests/products.rs`, `stock_addition_rejects_overflow`, `stock_addition_counts_held_quantities_toward_the_limit` | Companion HTTP tests for the boundary responses, with and without a hold. |

Under PostgreSQL's default Read Committed isolation, a competing update waits for the row and reevaluates its `WHERE` predicate against the committed row, but a subquery on another table still reads the statement's original snapshot. The handler therefore locks the Product row first, so the increment's snapshot includes every hold committed before the lock. That makes the lock and increment one transition. Removing the lock breaks this assumption, and the model does not check it.

The test harness runs every task on one database connection, so `cargo test` cannot exercise row lock contention. Check a change to the lock against a disposable database with separate connections.

The model explores both executions of two requests of one unit each against one existing Product, starting at 0, 2,147,483,645, or 2,147,483,646. It adds at most one one-unit hold at a time, assumes a working PostgreSQL connection and no other writers. It abstracts away input validation, authorization, missing Products, retries, arbitrary quantities, and database errors other than integer overflow. Payment, expiry, and the rest of the Checkout and Release behavior have separate invariants.

## Investigate a failure and update the model

Read the counterexample path using [statechart](../../../.claude/skills/statechart/SKILL.md). Replay it against the endpoint and a disposable PostgreSQL cluster. Register an on-sale Product, seed the starting Stock through the admin endpoint, send the two additions, then check both responses and the final catalog quantity. When the real behavior disagrees, check the model's statement boundary, current-row predicate, and isolation assumptions first.

To verify that the property detects a regression, copy `scripts/` to a scratch directory and set `CheckStockLimit = FALSE` in its `StockAddition.cfg`. Run the copied `check.sh`. TLC reports that the first addition reaches 2,147,483,647 and the second reaches `DatabaseOverflow`. The corresponding scratch application change removes the raw `stock <= ...` filter in `store`. Replaying with a Product seeded to 2,147,483,646 produces HTTP 204 and HTTP 500 instead of HTTP 204 and HTTP 409. Stock stays at the maximum in both cases.

For intended code changes, update the model to match the actual statements and their atomicity, repeat the clean and broken checks, and replay any new counterexample. Advance the sync commit only when the model and coverage match the code at the new commit. Use [maintain-formal-verification-skill](../maintain-formal-verification-skill/SKILL.md) to revisit the mapping after covered code changes.
