# API リファレンス

fresh-latch の HTTP API の一覧です。正式な仕様は [openapi.yaml](../openapi.yaml) にあります。この文書は、どの API がどこにあるかを把握するための要約です。値の型や制約は OpenAPI 仕様を優先してください。

すべての金額は、税込みや小数を含まない日本円の整数（`price`、`unit_price`）です。日時は ISO 8601 形式です。

## 公開 API（ゲスト購入者向け）

認証は不要です。購入者は、メールアドレスだけで注文します。

| メソッド | パス | 内容 | 主な応答 |
| --- | --- | --- | --- |
| GET | `/products` | 販売中の商品を ID の昇順で返す。在庫が 0 の商品も含む | 200 |
| POST | `/orders` | 注文を作り、在庫を 15 分間確保する | 201、409（在庫不足）、422 |
| GET | `/orders/{order_id}?email=...` | 注文 ID と注文時のメールアドレスが一致したときだけ注文を返す | 200、400、404 |
| POST | `/orders/{order_id}/payment` | モック決済の結果（`success` / `failure`）を記録する | 200、404、409、422 |

### 注文を作る（`POST /orders`）

リクエストは `email` と `items` です。`items` は 1 件以上 50 件以下で、同じ `product_id` を重ねて指定できません。各 `quantity` は、その商品の `per_order_limit` 以下にします。

```json
{
  "email": "buyer@example.com",
  "items": [
    { "product_id": 1, "quantity": 2 },
    { "product_id": 2, "quantity": 1 }
  ]
}
```

注文は全件を確保するか、1 件も確保しないかのどちらかです。在庫が足りない商品が 1 つでもあると、409 を返し、ほかの商品の在庫も減りません。同じ内容で再度注文すると、新しい注文が作られます。冪等性キーは対応していません。

### 注文を参照する（`GET /orders/{order_id}`）

注文 ID とメールアドレスの両方が一致したときだけ注文を返します。メールアドレスが一致しない場合と、注文 ID が存在しない場合は、同じ 404 を返します。注文の一覧は取得できません。（[ADR-0003](adr/0003-guest-checkout-order-lookup.md)）

### 決済を記録する（`POST /orders/{order_id}/payment`）

リクエストは `email` と `outcome`（`success` または `failure`）です。

- `success`：注文を `confirmed` にし、購入者への確認メールを非同期キュー（`jobs` テーブル）に入れる。メールは queue ワーカーが送るため、メール送信が失敗しても決済の応答は変わらない（現在のメール送信先はログ出力）
- `failure`：注文を `failed` にし、確保していた在庫を戻す（[ADR-0002](adr/0002-failed-payment-releases-hold.md)）
- 注文が期限切れか、すでに終了している状態（`confirmed`、`failed`、`expired`）の場合は 409 を返す

## 管理 API（API キーで保護）

すべてのリクエストに `X-Admin-API-Key` ヘッダーが必要です。値はサーバーの環境変数 `ADMIN_API_KEY` と一致させます。キーがない、または一致しない場合は 401 を返します。

| メソッド | パス | 内容 | 主な応答 |
| --- | --- | --- | --- |
| GET | `/admin/products` | 全商品を ID の昇順で返す（`Cache-Control: no-store`） | 200、401 |
| POST | `/admin/products` | 在庫 0 の商品を登録する | 201、401、422 |
| POST | `/admin/products/{product_id}/stock` | 在庫を追加する。確保中の数量を含めて上限（2147483647）を超える場合は 409 | 204、401、404、409、422 |

商品の登録では、`name`（1〜255 文字）、`price`（0 以上）、`per_order_limit`（1 以上）、`on_sale`（真偽値）を指定します。在庫は登録時には 0 です。在庫の追加には `POST /admin/products/{product_id}/stock` を使います。

```sh
curl -sS -X POST "$BASE_URL/admin/products" \
  -H "X-Admin-API-Key: $ADMIN_API_KEY" -H "Content-Type: application/json" \
  -d '{"name":"試験商品","price":100,"per_order_limit":5,"on_sale":true}'
```

## 内部 API（Cloud Scheduler 用）

`openapi.yaml` には含まれていません。`X-Scheduler-Key` ヘッダーが必要で、値は環境変数 `SCHEDULER_KEY` と一致させます。

| メソッド | パス | 内容 | 応答 |
| --- | --- | --- | --- |
| POST | `/internal/expired-holds/release` | 期限切れの未決済注文を、件数に関係なくすべて `expired` にし、在庫を戻す（100 件ずつ繰り返して処理する） | 200（`candidates` は今回処理した期限切れ候補の総数、`expired` は `expired` にした件数を返す）、401 |

Cloud Scheduler は毎分この API を呼びます。（[デプロイ](deployment.md)）

## その他

| メソッド | パス | 内容 |
| --- | --- | --- |
| GET | `/up` | ヘルスチェック。Cloud Run と GitHub Actions のデプロイ確認で使う |
| GET | `/api/version` | フレームワークのバージョンを返す |

## エラーの形式

エラーは JSON で返します。

```json
{ "message": "Insufficient stock for product 1." }
```

入力の検証に失敗した場合（422）は、フィールドごとの説明を `errors` に含みます。

```json
{
  "message": "The quantity field must not be greater than 5.",
  "errors": { "items.0.quantity": ["The quantity field must not be greater than 5."] }
}
```

## 関連

- [OpenAPI 仕様](../openapi.yaml)
- [設計](design.md)：注文の状態遷移と在庫の扱い
- [k6 の手順](../k6/README.md)：この API を使った負荷試験
