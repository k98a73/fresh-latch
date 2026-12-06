---
name: verify-stock-addition-formally
description: Model-check concurrent fresh-latch Stock Addition at the PostgreSQL integer limit. Use when changing POST /admin/products/{product_id}/stock, the products.stock column or type, the stock limit predicate, or the database update semantics.
---

# Verify Stock Addition formally

For an existing Product, two valid concurrent Stock Additions must finish without asking PostgreSQL to store a quantity above `i32::MAX`. At the limit, the API should reject the extra addition with HTTP 409 so an admin can distinguish a stock conflict from a server error.

## Run the model

Use Java 25 and the [TLA+ tools 1.7.4 release jar](https://github.com/tlaplus/tlaplus/releases/download/v1.7.4/tla2tools.jar). Set `TLA2TOOLS` to its absolute path and put Java on `PATH` or set `JAVA` to the absolute path of its executable. From the repository root, run:

```sh
bash .agents/skills/verify-stock-addition-formally/scripts/check.sh
```

The script verifies the jar checksum, runs TLC in a scratch directory, and returns its exit status. A clean run checks `NoDatabaseOverflow` and reports 13 distinct states. Use [statechart](../../../pstack/skills/statechart/SKILL.md) to interpret the result. Copy [the model](scripts/StockAddition.tla) and [the TLC configuration](scripts/StockAddition.cfg) to a scratch directory and use [the stock view](scripts/stock-view.mjs) to label steps in the chart.

## Coverage and sync

Synced to commit `1eddc48` (ft/k98-48-checkout-order-hold HEAD). `orders::store` is a new writer on `products.stock`; it is out of this model's "no other writers" scope and carries the checkout no-overselling invariant separately. Review the working-tree diff against that commit for these paths and check any change to the locked Laravel for Rust version or PostgreSQL transaction isolation.

| Code | Model |
| --- | --- |
| `src/routes/catalog.rs`, `routes` | The Stock Addition endpoint dispatches to `product_stock::store`. |
| `src/http/handlers/product_stock.rs`, `StockAddition` and `store` | Positive validated quantity. `AddStock` represents one conditional SQL increment on the current row. `Added` represents one updated row and HTTP 204. `Conflict` represents zero updated rows for an existing Product and HTTP 409. |
| `src/models/product.rs`, `Product::stock`; `database/migrations/0001_01_01_000003_create_products_table.rs`, `migrate` | `Stock` is a nonnegative PostgreSQL `integer` with a signed 32-bit maximum. `DatabaseOverflow` represents a rejected SQL statement with no stock change. |
| `tests/products.rs`, `stock_addition_rejects_overflow` | Companion HTTP test for the boundary response and the unchanged Stock after rejection. |

Under PostgreSQL's default Read Committed isolation, a competing update waits for the row and reevaluates its `WHERE` predicate against the committed row. Model the predicate and increment in one transition for that reason. If the implementation separates them, model their actual steps so TLC can interleave the operations.

The model explores both executions of two requests of one unit each against one existing Product, starting at 0, 2,147,483,645, or 2,147,483,646. It assumes a working PostgreSQL connection and no other writers. It abstracts away input validation, authorization, missing Products, retries, arbitrary quantities, and database errors other than integer overflow. Checkout, Holds, payment, and Release have separate invariants.

## Investigate a failure and update the model

Read the counterexample path using [statechart](../../../pstack/skills/statechart/SKILL.md). Replay it against the endpoint and a disposable PostgreSQL cluster. Register an on-sale Product, seed the starting Stock through the admin endpoint, send the two additions, then check both responses and the final catalog quantity. When the real behavior disagrees, check the model's statement boundary, current-row predicate, and isolation assumptions first.

To verify that the property detects a regression, copy `scripts/` to a scratch directory and set `CheckStockLimit = FALSE` in its `StockAddition.cfg`. Run the copied `check.sh`. TLC reports that the first addition reaches 2,147,483,647 and the second reaches `DatabaseOverflow`. The corresponding scratch application change removes the `Product::stock.le(i32::MAX - input.quantity)` filter in `store`. Replaying with a Product seeded to 2,147,483,646 produces HTTP 204 and HTTP 500 instead of HTTP 204 and HTTP 409. Stock stays at the maximum in both cases.

For intended code changes, update the model to match the actual statements and their atomicity, repeat the clean and broken checks, and replay any new counterexample. Advance the sync commit only when the model and coverage match the code at the new commit. Use [maintain-formal-verification-skill](../maintain-formal-verification-skill/SKILL.md) to revisit the mapping after covered code changes.
