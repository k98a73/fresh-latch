# Checkout

A Guest Buyer posts an order and the API creates a pending Order that holds the requested Stock for 15 minutes. All Order Items are held together or the whole checkout fails.

## Sub-features

- A valid checkout returns 201 with `status: "pending"`, an `expires_at` 15 minutes out, and the unit price snapshotted per Order Item.
- Held Stock disappears from `available_quantity` in the public catalog.
- Insufficient Stock returns 409 and holds nothing — including the satisfiable items of a multi-item order.
- Invalid input (bad email, duplicate product_id, quantity over the Per-order Limit, unknown or off-sale product) returns 422 with field errors.
- Concurrent checkouts never oversell: only as many orders as the Stock allows get 201, the rest get 409.

## How to get to it (user POV)

Call `POST /orders` without an API key. Register merchandise and Stock through the admin API first.

## Driving it with curl

Use a fresh cluster and the request helper from [the skill](../SKILL.md).

```bash
request rice 201 POST /admin/products admin \
  '{"name":"Rice","price":500,"per_order_limit":5,"on_sale":true}'
rice_id=$(jq -er '.id' "$proof/rice.json")
request rice-stock 204 POST "/admin/products/$rice_id/stock" admin '{"quantity":3}'
request beans 201 POST /admin/products admin \
  '{"name":"Beans","price":300,"per_order_limit":10,"on_sale":true}'
beans_id=$(jq -er '.id' "$proof/beans.json")
request beans-stock 204 POST "/admin/products/$beans_id/stock" admin '{"quantity":2}'
request order-ok 201 POST /orders public \
  "{\"email\":\"buyer@example.com\",\"items\":[{\"product_id\":$rice_id,\"quantity\":1}]}"
jq -e '.status == "pending" and .items[0].unit_price == 500 and .expires_at != null' \
  "$proof/order-ok.json"
request after-order-catalog 200 GET /products public
jq -e --argjson rice "$rice_id" \
  '.[] | select(.id == $rice) | .available_quantity == 2' \
  "$proof/after-order-catalog.json"
request order-too-many 409 POST /orders public \
  "{\"email\":\"b@example.com\",\"items\":[{\"product_id\":$rice_id,\"quantity\":5}]}"
request order-over-limit 422 POST /orders public \
  "{\"email\":\"b@example.com\",\"items\":[{\"product_id\":$rice_id,\"quantity\":6}]}"
request order-dup 422 POST /orders public \
  "{\"email\":\"b@example.com\",\"items\":[{\"product_id\":$rice_id,\"quantity\":1},{\"product_id\":$rice_id,\"quantity\":1}]}"
request order-partial 409 POST /orders public \
  "{\"email\":\"b@example.com\",\"items\":[{\"product_id\":$rice_id,\"quantity\":1},{\"product_id\":$beans_id,\"quantity\":5}]}"
request after-partial-catalog 200 GET /products public
jq -e --argjson rice "$rice_id" \
  '.[] | select(.id == $rice) | .available_quantity == 2' \
  "$proof/after-partial-catalog.json"
```

For the no-oversell invariant, fire parallel checkouts whose total demand exceeds Stock (e.g. `seq 5 | xargs -P5` posting one unit each against Stock of 3) and assert the count of 201s equals the Stock, the rest are 409, and `available_quantity` ends at 0.

## Gotchas

- The Per-order Limit is per Product; quantity above it is a 422, not a 409. Seed Stock above the limit to tell them apart.
- A 409 rollback restores every earlier decrement in the same checkout, so re-check `available_quantity` on the satisfiable product after a multi-item failure.
- Idempotency keys are not supported: a retry creates a new Order and a new Hold.
- Holds also lower the `stock` field in `GET /admin/products`, not only `available_quantity`. Seeding Stock of 3 and holding 3 units shows `stock: 0` to the admin.
- An expired hold returns its Stock only when the expiry batch runs (`orders:release-expired-holds` or `POST /internal/expired-holds/release`). Until then, expired holds still lower `available_quantity`.
