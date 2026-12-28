# Payment

A Guest Buyer records a mock payment outcome for a pending Order, again naming the checkout email. Success confirms the Order; failure marks it failed and releases every held unit back to Stock.

## Sub-features

- `outcome: "success"` returns 200 and moves the Order to `confirmed`, keeping the held Stock.
- `outcome: "failure"` returns 200, moves the Order to `failed`, and restores `available_quantity` for every Order Item.
- A mismatched email and a nonexistent id return the same 404.
- A second payment on a terminal Order returns 409; so does a payment after `expires_at`.
- Unknown or missing `outcome` values are rejected as invalid input.

## How to get to it (user POV)

Call `POST /orders/{order_id}/payment` without an API key after placing an order. Mock payment is enabled when `APP_ENV` is `local` or `testing`, or when `MOCK_PAYMENT_ENABLED=true`. Otherwise the endpoint returns 403 before it looks up the order.

## Driving it with curl

Use a fresh cluster and the request helper from [the skill](../SKILL.md). Register a product, seed Stock, and place orders first.

```bash
request rice 201 POST /admin/products admin \
  '{"name":"Rice","price":500,"per_order_limit":5,"on_sale":true}'
rice_id=$(jq -er '.id' "$proof/rice.json")
request rice-stock 204 POST "/admin/products/$rice_id/stock" admin '{"quantity":3}'
request order 201 POST /orders public \
  "{\"email\":\"buyer@example.com\",\"items\":[{\"product_id\":$rice_id,\"quantity\":1}]}"
order_id=$(jq -er '.id' "$proof/order.json")
request pay-wrong-email 404 POST "/orders/$order_id/payment" public \
  '{"email":"x@example.com","outcome":"success"}'
request pay-fail 200 POST "/orders/$order_id/payment" public \
  '{"email":"buyer@example.com","outcome":"failure"}'
jq -e '.status == "failed"' "$proof/pay-fail.json"
request catalog-after-fail 200 GET /products public
jq -e --argjson rice "$rice_id" \
  '.[] | select(.id == $rice) | .available_quantity == 3' \
  "$proof/catalog-after-fail.json"
request pay-again 409 POST "/orders/$order_id/payment" public \
  '{"email":"buyer@example.com","outcome":"success"}'
request order2 201 POST /orders public \
  "{\"email\":\"buyer@example.com\",\"items\":[{\"product_id\":$rice_id,\"quantity\":1}]}"
order2_id=$(jq -er '.id' "$proof/order2.json")
request pay-ok 200 POST "/orders/$order2_id/payment" public \
  '{"email":"buyer@example.com","outcome":"success"}'
jq -e '.status == "confirmed"' "$proof/pay-ok.json"
```

## Gotchas

- Releasing Stock on failure restores every Order Item, not only the last one; check `available_quantity` for each product on multi-item failures.
- A retry on a `failed` Order is a 409, not a retry of the release: failed Orders never hold Stock again.
- A success queues an `OrderConfirmed` mail job. Nothing sends it unless a queue worker runs, so the journey checks only that the response is 200 and does not assert delivery.
