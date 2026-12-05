# Admin products

An admin registers a product and lists all registered products with stock and sale status.

## Sub-features

- New products start at zero stock.
- The admin list includes both on-sale and off-sale products in ID order.
- Invalid registration returns field errors without writing a row.

## How to get to it (user POV)

Call `POST /admin/products` and `GET /admin/products` with `X-Admin-API-Key`.

## Driving it with curl

Use a fresh cluster and the request helper from [the skill](../SKILL.md).

```bash
request admin-empty 200 GET /admin/products admin
jq -e '. == []' "$proof/admin-empty.json"
request invalid-product 422 POST /admin/products admin \
  '{"name":"","price":500,"per_order_limit":2,"on_sale":true}'
jq -e '.errors.name | length > 0' "$proof/invalid-product.json"
request rice 201 POST /admin/products admin \
  '{"name":"Rice","price":500,"per_order_limit":2,"on_sale":true}'
request tea 201 POST /admin/products admin \
  '{"name":"Tea","price":400,"per_order_limit":1,"on_sale":false}'
request admin-catalog 200 GET /admin/products admin
jq -e --slurpfile rice "$proof/rice.json" --slurpfile tea "$proof/tea.json" '
  . == [$rice[0], $tea[0]] and
  .[0].id < .[1].id and map({name,price,per_order_limit,on_sale,stock}) == [
    {name:"Rice",price:500,per_order_limit:2,on_sale:true,stock:0},
    {name:"Tea",price:400,per_order_limit:1,on_sale:false,stock:0}
  ]' "$proof/admin-catalog.json"
```

## Gotchas

- Registration takes `name`, `price` in whole yen, `per_order_limit`, and `on_sale`. Use the separate stock endpoint to add units.
- Compare the independent list with the creation responses so unexpected rows and ignored input are visible.
