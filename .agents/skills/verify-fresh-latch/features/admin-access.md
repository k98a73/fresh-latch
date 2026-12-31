# Admin access

Admin routes require the configured API key. Buyers can list products anonymously.

## Sub-features

- A missing or invalid key yields 401 on every admin endpoint, including stock reduction.
- Rejected writes leave catalog state intact.
- The configured key enables authorized requests.

## How to get to it (user POV)

Send `X-Admin-API-Key` on requests to `/admin/products`, `/admin/products/{product_id}/stock` and `/admin/products/{product_id}/stock/reductions`. Omit the key on `GET /products`.

## Driving it with curl

Use a fresh cluster and the request helper from [the skill](../SKILL.md). Register a fixture with the configured key so the stock-write rejection checks a real product.

```bash
product='{"name":"Rice","price":500,"per_order_limit":2,"on_sale":true}'
request rice 201 POST /admin/products admin "$product"
id=$(jq -er '.id' "$proof/rice.json")
request anonymous-list 401 GET /admin/products public
request anonymous-register 401 POST /admin/products public "$product"
request anonymous-stock 401 POST "/admin/products/$id/stock" public '{"quantity":1}'
(
  admin_key=$(openssl rand -hex 24)
  request wrong-key-list 401 GET /admin/products admin
  request wrong-key-register 401 POST /admin/products admin "$product"
  request wrong-key-stock 401 POST "/admin/products/$id/stock" admin '{"quantity":1}'
  request wrong-key-reduction 401 POST "/admin/products/$id/stock/reductions" admin '{"quantity":1}'
)
request authorized-list 200 GET /admin/products admin
jq -e --argjson id "$id" 'length == 1 and .[0].id == $id and .[0].stock == 0' \
  "$proof/authorized-list.json"
request buyer-list 200 GET /products public
jq -e --argjson id "$id" 'length == 1 and .[0].id == $id and .[0].available_quantity == 0' \
  "$proof/buyer-list.json"
```

## Gotchas

- Keep the wrong key inside the subshell so the follow-up state check uses the configured key.
- Capture status and response body without curl tracing or request header dumps.
