# API リファレンス

fresh-latch の HTTP API の一覧です。正式な仕様は [openapi.yaml](../openapi.yaml) にあります。この文書は、どの API がどこにあるかを把握するための要約です。値の型や制約は OpenAPI 仕様を優先してください。

すべての金額は、税込みや小数を含まない日本円の整数（`price`、`unit_price`）です。日時は ISO 8601 形式です。

## 公開 API（ゲスト購入者向け）

認証は不要です。購入者は、メールアドレスだけで注文します。

| メソッド | パス | 内容 | 主な応答 |
| --- | --- | --- | --- |
| GET | `/products` | 販売中の商品を ID の昇順で返す。在庫が 0 の商品も含む | 200、429 |
| POST | `/orders` | 注文を作り、在庫を 15 分間確保する | 201、409（在庫不足）、422、429 |
| GET | `/orders/{order_id}?email=...` | 注文 ID と注文時のメールアドレスが一致したときだけ注文を返す | 200、400、404、429 |
| POST | `/orders/{order_id}/payment` | モック決済の結果（`success` / `failure`）を記録する。本番では無効（後述） | 200、403、404、409、422、429 |

公開 API には[レート制限](#レート制限)があります。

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

メールアドレスは、前後の空白を除き小文字にして保存します。応答の `email` も保存した形です。メールアドレスの形式の検証は変わりません。

### 注文を参照する（`GET /orders/{order_id}`）

注文 ID とメールアドレスの両方が一致したときだけ注文を返します。メールアドレスは大文字小文字と前後の空白を区別せずに照合します。メールアドレスが一致しない場合と、注文 ID が存在しない場合は、同じ 404 を返します。注文の一覧は取得できません。（[ADR-0003](adr/0003-guest-checkout-order-lookup.md)）

### 決済を記録する（`POST /orders/{order_id}/payment`）

リクエストは `email` と `outcome`（`success` または `failure`）です。

- `success`：注文を `confirmed` にし、購入者への確認メールを非同期キュー（`jobs` テーブル）に入れる。メールは queue ワーカーが送るため、メール送信が失敗しても決済の応答は変わらない（現在のメール送信先はログ出力）
- `failure`：注文を `failed` にし、確保していた在庫を戻す（[ADR-0002](adr/0002-failed-payment-releases-hold.md)）
- 注文が期限切れか、すでに終了している状態（`confirmed`、`failed`、`expired`）の場合は 409 を返す
- モック決済は `MOCK_PAYMENT_ENABLED` で有効・無効を切り替えます。省略時は `APP_ENV` が `local` か `testing` のときだけ有効で、本番（`production` など）では無効です。無効のときは、注文を調べる前に 403（`{"message":"Mock payment is disabled."}`）を返し、注文は変わりません。（[設定](setup.md)）

## 管理 API（API キーで保護）

すべてのリクエストに `X-Admin-API-Key` ヘッダーが必要です。値はサーバーの環境変数 `ADMIN_API_KEY` と一致させます。キーがない、または一致しない場合は 401 を返します。

| メソッド | パス | 内容 | 主な応答 |
| --- | --- | --- | --- |
| GET | `/admin/products` | 全商品を ID の昇順で返す（`Cache-Control: no-store`） | 200、401 |
| POST | `/admin/products` | 在庫 0 の商品を登録する | 201、401、422 |
| POST | `/admin/products/{product_id}/stock` | 在庫を追加する。確保中の数量を含めて上限（2147483647）を超える場合は 409。`Idempotency-Key` ヘッダーを任意で付けられる（後述） | 204、401、404、409、422 |
| POST | `/admin/products/{product_id}/stock/reductions` | 販売可能な在庫を減らす。減らす数が販売可能な在庫を超える場合は 409 で、在庫は変わらない。確保中・確定済みの数量には触れない（後述） | 204、401、404、409、422 |

在庫の追加で `Idempotency-Key` ヘッダーを付けると、同じキーでの再送で在庫が二重に増えないようにできます。

- キーは 1〜255 文字です。空や 256 文字以上の場合は 422（`errors` の `Idempotency-Key` に理由）を返します。
- 同じ商品・同じキー・同じ数量で再送すると、在庫は変えずに 204 を返します。最初の追加が成功した後の再送に限ります。
- 同じキーで数量が違う場合は 422（`{"message":"The Idempotency-Key was already used for a different request."}`）を返し、在庫は変えません。
- キーは商品ごとに区切ります。同じキーを別の商品に使うと、別の在庫として扱います。
- キーに有効期限はありません。同じ商品・同じキーの追加は、時間が経っても二重に加算されません。キーは操作ごとに一意の値にしてください（例: 入荷ごとに別の ID を使う）。
- 上限超過（409）で失敗した追加は記録しないため、同じキーで再送できます。

在庫の減算（`POST /admin/products/{product_id}/stock/reductions`）は、入荷数の誤入力などを直すためのものです。`quantity`（1 以上）だけを受け取り、販売可能な在庫が `quantity` 以上のときだけ減らします。確保中・確定済みの注文の数量は販売可能な在庫に含まれないため、減算がそれらを下回ることはありません。減算には `Idempotency-Key` はありません。

商品の登録では、`name`（1〜255 文字）、`price`（0 以上）、`per_order_limit`（1 以上）、`on_sale`（真偽値）を指定します。在庫は登録時には 0 です。在庫の追加には `POST /admin/products/{product_id}/stock` を使います。

```sh
curl -sS -X POST "$BASE_URL/admin/products" \
  -H "X-Admin-API-Key: $ADMIN_API_KEY" -H "Content-Type: application/json" \
  -d '{"name":"試験商品","price":100,"per_order_limit":5,"on_sale":true}'
```

## レート制限

公開 API は、クライアントの IP アドレスごとに 1 分あたりの回数を制限します。ルートごとに別の枠を使います。

| ルート | 1 分あたりの上限 |
| --- | --- |
| `GET /products` | 120 |
| `POST /orders` | 30 |
| `GET /orders/{order_id}` | 60 |
| `POST /orders/{order_id}/payment` | 30 |

上限を超えると 429 を返し、`Retry-After` ヘッダーに待つべき秒数を入れます。本文は通常のエラー形式（`{"message":"Too Many Attempts."}`）です。管理 API と内部 API は対象外です。クライアントの IP アドレスは、Cloud Run のフロントが付けた `X-Forwarded-For` から判定します。上限の値は、購入者が数分に数回操作する想定で決めています。

検証用環境では `RATE_LIMIT_ENABLED=false` にすると、この制限を適用しません（既定は `true`。[設定](setup.md)）。本番では設定しません。

## 内部 API（Cloud Scheduler 用）

`openapi.yaml` には含まれていません。`X-Scheduler-Key` ヘッダーが必要で、値は環境変数 `SCHEDULER_KEY` と一致させます。

| メソッド | パス | 内容 | 応答 |
| --- | --- | --- | --- |
| POST | `/internal/expired-holds/release` | 期限切れの未決済注文を `expired` にし、在庫を戻す。1 回の呼び出しで処理するのは最大 10 バッチ（100 件ずつ、最大 1,000 件）で、残りは次の呼び出し（毎分）に任せる | 200（`candidates` は今回処理した期限切れ候補の総数、`expired` は `expired` にした件数を返す）、401 |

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
