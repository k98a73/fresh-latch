# Public catalog

Buyers see the on-sale assortment, unit prices, per-order limits, and available quantities.

## Sub-features

- An empty catalog returns an empty array.
- On-sale products are sorted by ID, including products with zero stock.
- Off-sale products are hidden even when they have stock.

## How to get to it (user POV)

Call `GET /products` without an API key.

## Driving it with curl

Use the launch, doctor, and request helper from [the skill](../SKILL.md). Set up merchandise through the admin API.

```bash
request catalog-empty 200 GET /products public
jq -e '. == []' "$proof/catalog-empty.json"
request rice 201 POST /admin/products admin \
  '{"name":"Rice","price":500,"per_order_limit":2,"on_sale":true}'
request tea 201 POST /admin/products admin \
  '{"name":"Tea","price":400,"per_order_limit":1,"on_sale":false}'
request miso 201 POST /admin/products admin \
  '{"name":"Miso","price":300,"per_order_limit":3,"on_sale":true}'
rice_id=$(jq -er '.id' "$proof/rice.json")
tea_id=$(jq -er '.id' "$proof/tea.json")
miso_id=$(jq -er '.id' "$proof/miso.json")
request tea-stock 204 POST "/admin/products/$tea_id/stock" admin '{"quantity":5}'
request miso-stock 204 POST "/admin/products/$miso_id/stock" admin '{"quantity":3}'
request catalog-listed 200 GET /products public
jq -e --argjson rice "$rice_id" --argjson miso "$miso_id" '
  . == [
    {id:$rice,name:"Rice",price:500,per_order_limit:2,available_quantity:0},
    {id:$miso,name:"Miso",price:300,per_order_limit:3,available_quantity:3}
  ]' "$proof/catalog-listed.json"
psql "$db_url" -X -v ON_ERROR_STOP=1 -At -F '|' -c \
  "SELECT name, stock, on_sale FROM products ORDER BY id" >"$proof/catalog-db.txt"
diff -u <(printf 'Rice|0|t\nTea|5|f\nMiso|3|t\n') "$proof/catalog-db.txt"
```

## Gotchas

- Use IDs returned by registration. The public response exposes `available_quantity`; the stored stock is `stock`.
- A fixture creation or stock-addition failure invalidates the journey. Retain its response before cleaning up and retrying.
