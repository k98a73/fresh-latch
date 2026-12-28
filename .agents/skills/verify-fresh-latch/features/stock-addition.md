# Stock addition

An admin adds units to a registered product and checks the total from both listings.

## Sub-features

- Multiple additions accumulate.
- Zero units are invalid, missing IDs return 404, and exceeding the integer limit returns 409. The limit counts current stock, plus units held by pending orders, plus the addition.
- Failed additions preserve the previous stock.
- An optional `Idempotency-Key` header (1 to 255 characters, never expires, scoped per product) makes a retry with the same key and quantity return 204 without adding again. The same key with a different quantity returns 422. A 409 failure is not recorded, so the same key can be retried.

## How to get to it (user POV)

After product registration, send `POST /admin/products/{product_id}/stock` with `X-Admin-API-Key` and a JSON `quantity`.

## Driving it with curl

Use a fresh cluster and the request helper from [the skill](../SKILL.md).

```bash
request rice 201 POST /admin/products admin \
  '{"name":"Rice","price":500,"per_order_limit":2,"on_sale":true}'
id=$(jq -er 'select(.stock == 0) | .id' "$proof/rice.json")
path="/admin/products/$id/stock"
request add-three 204 POST "$path" admin '{"quantity":3}'
request add-two 204 POST "$path" admin '{"quantity":2}'
request admin-after-add 200 GET /admin/products admin
jq -e --argjson id "$id" '. | length == 1 and .[0].id == $id and .[0].stock == 5' \
  "$proof/admin-after-add.json"
request zero-stock 422 POST "$path" admin '{"quantity":0}'
jq -e '.errors.quantity | length > 0' "$proof/zero-stock.json"
request missing-product 404 POST "/admin/products/$((id + 1))/stock" admin '{"quantity":1}'
request overflow 409 POST "$path" admin '{"quantity":2147483647}'
request admin-after-reject 200 GET /admin/products admin
diff -u "$proof/admin-after-add.json" "$proof/admin-after-reject.json"
request public-after-reject 200 GET /products public
jq -e --argjson id "$id" 'length == 1 and .[0].id == $id and .[0].available_quantity == 5' \
  "$proof/public-after-reject.json"
```

## Gotchas

- Successful additions return 204 with an empty body. Read state back from the list.
- The missing-product request assumes this journey created the only row.
- The request helper has no header argument. Send `Idempotency-Key` requests with `curl -H 'Idempotency-Key: …'` and write the response to `$proof`, rather than adding a header parameter to the shared helper.
