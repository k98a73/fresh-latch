# Order lookup

A Guest Buyer fetches their Order by id together with the email given at checkout. The order is returned only when both match; a mismatched email and a nonexistent id return the same 404. Orders cannot be listed.

## Sub-features

- A matching id and email return 200 with `id`, `email`, `status`, `items`, and `expires_at`.
- The email match ignores letter case and surrounding spaces, because checkout and lookup both normalize the email.
- A mismatched email and a nonexistent id both return 404 with `Order not found.`
- A missing, empty, or malformed `email` parameter returns 400.
- A non-integer, negative, or zero id returns 404; `GET /orders` (listing) returns 405 because `/orders` is registered only for POST.

## How to get to it (user POV)

Call `GET /orders/{order_id}?email=` without an API key after placing an order.

## Driving it with curl

Use a fresh cluster and the request helper from [the skill](../SKILL.md). Register a product, seed Stock, and place an order first.

```bash
request rice 201 POST /admin/products admin \
  '{"name":"Rice","price":500,"per_order_limit":2,"on_sale":true}'
rice_id=$(jq -er '.id' "$proof/rice.json")
request rice-stock 204 POST "/admin/products/$rice_id/stock" admin '{"quantity":3}'
request order 201 POST /orders public \
  "{\"email\":\"buyer@example.com\",\"items\":[{\"product_id\":$rice_id,\"quantity\":1}]}"
order_id=$(jq -er '.id' "$proof/order.json")
request lookup-ok 200 GET "/orders/$order_id?email=buyer@example.com" public
jq -e --argjson id "$order_id" \
  '.id == $id and .status == "pending" and .items[0].unit_price == 500 and .expires_at != null' \
  "$proof/lookup-ok.json"
request lookup-wrong-email 404 GET "/orders/$order_id?email=other@example.com" public
request lookup-unknown-id 404 GET "/orders/999999?email=buyer@example.com" public
request lookup-no-email 400 GET "/orders/$order_id" public
request lookup-bad-email 400 GET "/orders/$order_id?email=not-an-email" public
request lookup-list 405 GET /orders public
```

## Gotchas

- The lookup stays reachable after checkout: a confirmed order still answers 200 to the matching id and email.
- The unknown-id request assumes this journey created the only orders, so a large id is guaranteed absent.
- The lookup is throttled to 60 requests per minute per client. Keep a run under that rate, or it gets 429.
