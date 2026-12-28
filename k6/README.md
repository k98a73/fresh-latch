# k6 負荷試験の実行手順（K98-55）

デプロイ済みの Cloud Run 環境に対して「商品一覧 → 注文作成 → 決済」を再現し、在庫の不変条件（保留中と確定済みの数量の合計が投入数を超えないこと）を確認する手順です。

- シナリオ: `checkout-load.js`
- 不変条件の確認 SQL: `verify-invariant.sql`

## 前提

- k6 v1.4.2 を使う（ローカル検証は v1.4.2 で行った）。
- 試験は本番以外の Cloud Run 環境（検証用の環境）に対して行い、試験用の商品だけを登録する。
- **本番に対して実行しない。** 本番はモック決済が無効（`MOCK_PAYMENT_ENABLED` 未設定かつ `APP_ENV=production`）のため、決済が 403 になり、負荷試験の前提が成り立たない。また、本番の在庫と注文に試験データを入れない。
- 決済を含むシナリオは、モック決済が有効な環境で実行する。有効になるのは `APP_ENV` が `local` か `testing` のとき、または `MOCK_PAYMENT_ENABLED=true` のときである。検証用の環境では `MOCK_PAYMENT_ENABLED=true` を設定しておく。
- 管理用キー（`ADMIN_API_KEY`）、スケジューラキー（`SCHEDULER_KEY`）、`DATABASE_URL` は Google Secret Manager から取得し、シェル変数に入れる。値をログやレポートに出力しない。
- k6 の利用統計送信を止める場合は `K6_NO_USAGE_REPORT=true` を設定する。

```sh
export BASE_URL="https://<service>.run.app"   # 末尾の / なし
export K6_NO_USAGE_REPORT=true
```

## 1. 試験商品を用意し、初期在庫を記録する

試験商品を登録し（在庫 0）、試験開始前の在庫をそのまま記録する。

```sh
curl -sS -X POST "$BASE_URL/admin/products" \
  -H "X-Admin-API-Key: $ADMIN_API_KEY" -H "Content-Type: application/json" \
  -d '{"name":"K98-55 試験商品 A","price":100,"per_order_limit":5,"on_sale":true}'

curl -sS -X POST "$BASE_URL/admin/products/<product_id>/stock" \
  -H "X-Admin-API-Key: $ADMIN_API_KEY" -H "Content-Type: application/json" \
  -d '{"quantity":1000}'
```

試験前の在庫は次で確認し、`initial_stock` として記録する。

```sh
curl -sS "$BASE_URL/admin/products" -H "X-Admin-API-Key: $ADMIN_API_KEY"
```

試験中に `POST /admin/products/{id}/stock` で追加投入した数量の合計は `injected` として記録する。記録は次の表にまとめる。

| product_id | initial_stock | injected | 備考 |
| --- | --- | --- | --- |
|  |  |  |  |

## 2. 各シナリオを実行する

試験の前に、検証用環境で `RATE_LIMIT_ENABLED=false` と `MOCK_PAYMENT_ENABLED=true` を設定する。レート制限が有効なままだと、同じ IP からの注文が 1 分 30 件で 429 になり、在庫が尽きる前に試験が止まって 409 の競合を検証できない。試験が終わったら、両方を元の値（`RATE_LIMIT_ENABLED` は `true`、`MOCK_PAYMENT_ENABLED` は本番と同じ未設定）に戻す。

シナリオは `SCENARIO` で選ぶ。`PRODUCT_IDS` は試験商品の ID をカンマ区切りで渡す。

### 2-1. 単一商品の在庫競合

同じ商品に多数の購入者が数量 1 で注文する。在庫を超えた分は 409 になることを確認する。在庫が尽きた後も注文は送り続け、409 は `orders_insufficient_stock` に集計される。

```sh
SCENARIO=single PRODUCT_IDS=<product_id> STAGE_VUS=200 RAMP=30s HOLD=1m \
  k6 run k6/checkout-load.js
```

### 2-2. 複数商品の一部不足（ロールバック）

2 商品を 1 注文にまとめる。不足している商品が 1 つでもあると注文全体が 409 になり、もう一方の商品の在庫が減らないことを確認する。

サーバーは商品を **ID の昇順** に引き当てる。在庫 0 の商品は、在庫のある商品より **ID を大きくする**。逆にすると、在庫のある商品を先に引き当ててから 409 になり、ロールバックを通らずに合格してしまう。

```sh
SCENARIO=multi PRODUCT_IDS=<product_a>,<product_b> STAGE_VUS=20 RAMP=10s HOLD=30s \
  k6 run k6/checkout-load.js
```

### 2-3. 未決済の Hold の期限切れと再引当

1. 決済しない購入者だけで注文を作る（`ABANDON_RATE=1`）。

   ```sh
   SCENARIO=single PRODUCT_IDS=<product_id> ABANDON_RATE=1 STAGE_VUS=10 RAMP=5s HOLD=20s \
     k6 run k6/checkout-load.js
   ```

2. 在庫が減ったままであることを `GET /products` で確認する。
3. 15 分以上待つ（本番は Cloud Scheduler が毎分 `POST /internal/expired-holds/release` を呼ぶ）。
4. 期限切れの Release を手動で呼ぶ（本番の定期実行で済んでいれば不要）。1 回の呼び出しで処理するのは最大 1,000 件（10 バッチ）のため、`expired` が 0 になるまで繰り返す。

   ```sh
   until curl -sS -X POST "$BASE_URL/internal/expired-holds/release" \
     -H "X-Scheduler-Key: $SCHEDULER_KEY" | tee /dev/stderr | grep -q '"expired":0'; do
     sleep 2
   done
   ```

5. 在庫が戻ったことを確認し、`SCENARIO=single` で再び注文して再引当できることを確認する。

### 2-4. 段階的な負荷（同時 1,000 → 2,500 → 5,000 購入者）

段階ごとに別の実行として行う。前段階の結果を見てから次へ進む。

段階の前に、在庫が注文の合計数量を十分に上回るよう補充する。在庫が尽きると以降は 409 だけが増え、注文作成と決済の性能を測れなくなる。補充した数量は `verify-invariant.sql` の `injected` に加算する。

結果ファイルの出力先を作る。

```sh
mkdir -p k6/results
```

```sh
SCENARIO=mixed PRODUCT_IDS=<product_ids> STAGE_VUS=1000 RAMP=2m HOLD=5m PAYMENT_FAILURE_RATE=0.1 ABANDON_RATE=0.1 \
  k6 run --summary-export k6/results/stage-1000.json k6/checkout-load.js
```

`STAGE_VUS` を `2500`、`5000` に変えて同様に実行する。

次の段階へ進む判断は、主に次の値を見て行う。

- `http_req_duration{name:create_order}` と `http_req_duration{name:payment}` の p(95)
- `unexpected_errors`（5xx・タイムアウト・想定外のステータス）の割合
- DB 接続数（Cloud SQL / Supabase 側のダッシュボード）

しきい値（p(95) < 1000ms、`unexpected_errors` < 1%）は暫定値である。違反しても k6 は実行を止めないので、打ち止めの根拠はレポートに記録する。

### 2-5. 429 と 403 の扱い

- **429（レート制限）**: 公開 API は 1 クライアント（IP）あたりの回数を制限している（商品一覧 120 件/分、注文作成 30 件/分、決済 30 件/分）。1 つの IP から負荷をかけると 429 が出るのは想定どおりなので、`unexpected_errors` には数えず、`rate_limited` に数える。429 の割合が増えたかは `rate_limited` を `http_reqs`（全リクエスト数）で割って読む。
- **403（モック決済の無効化）**: `POST /orders/{id}/payment` が 403 を返すのは、そのサーバーでモック決済が無効なとき。想定内として `payment_disabled` に数え、`unexpected_errors` には数えない。`payment_disabled` が 0 でない結果は、決済を含む試験として成立していない（`payments_success` / `payments_failure` が 0 になる）。
- 本番の `BASE_URL` に対して決済を含むシナリオ（2-1 から 2-4）を実行すると、決済は 403 になる。そのため、本番に対して実行しない（前提を参照）。
- 既存の判定は変えていない。注文作成の 201、決済の 200 だけを成功として数え、409 は `orders_insufficient_stock` に数える。
- `unexpected_errors`（しきい値 `rate<0.01`）は、5xx・タイムアウト・上の 2 つ以外の想定外のステータスだけを数える。429 と 403 は含まない。
- `rate_limited` と `payment_disabled` にはしきい値を付けていない。
- 429 と 403 を `unexpected_errors` に入れない理由：どちらもサーバーが仕様どおりに返す応答です。429 は 1 クライアントあたりの上限、403 はそのサーバーでモック決済が無効なことを示します。障害ではないので、5xx・タイムアウトと同じ割合に混ぜると、障害の有無が読めなくなります。
- 結果を読むときの注意：`unexpected_errors` が 1% 未満でも、試験が目的どおりに行われたとは限りません。
  - `rate_limited` が多い場合、注文の競合や決済の結果は十分に測れていません。429 の割合（`rate_limited` ÷ `http_reqs`）を結果と一緒に記録してください。
  - `payment_disabled` が 0 でない場合、決済は試験されていません。決済の結果（`payments_success` / `payments_failure`）が 0 でないことを確認してください。
  - 409（在庫不足）は `orders_insufficient_stock` に数えます。`unexpected_errors` の割合には入りません。

## 3. 不変条件を確認する

各段階の引当・決済の後と、期限切れ Release の後に実行する。`verify-invariant.sql` の `ledger` の値を、手順 1 で記録した `initial_stock` と `injected` に置き換えてから実行する。

```sh
psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -f k6/verify-invariant.sql
```

判定基準は次のとおり。

- 商品ごとに `stock_non_negative` が `true`
- 商品ごとに `balanced` が `true`（`initial_stock + injected = stock + pending の数量 + confirmed の数量`）
- `orders_without_items` が `0`

`ledger` に書いた `product_id` が商品として存在しない場合、その行の `stock` は空（NULL）になり、`stock_non_negative` と `balanced` は `false` になる。ledger の記入ミスはこれで検出する。

SQL は `REPEATABLE READ` の読み取り専用トランザクションで実行し、一貫したスナップショットの上で確認する。

## 4. 結果の記録

レポートには次を記録する。

| 項目 | 値 |
| --- | --- |
| 実行日時・BASE_URL（ホスト名のみ） |  |
| シナリオ・STAGE_VUS |  |
| 実行の有無と打ち止めの根拠（段階ごと） |  |
| create_order / payment の p(95) |  |
| orders_created / orders_insufficient_stock / orders_abandoned |  |
| payments_success / payments_failure |  |
| unexpected_errors（想定外の割合） |  |
| http_5xx_errors / http_timeouts |  |
| rate_limited（429）/ payment_disabled（403） |  |
| DB 接続数の最大値 |  |
| SQL 検証値（商品ごとの balanced と stock_non_negative） |  |

409（在庫不足）は想定内として別に数える。5xx（`http_5xx_errors`）とタイムアウト（`http_timeouts`）は不具合の候補として別に報告する。

## 補足

- `k6/results/` は実行結果の出力先。生データ（summary の JSON）は Git に含めない。結果の数値は [検証レポート](../docs/verification-report.md) に記録する。
- 本番の Cloud Run 以外（ローカル）で実施した場合は、レポートに実行環境を明記する。
- 公開 API にはクライアントごとのレート制限があります（[API リファレンス](../docs/api.md#レート制限)）。負荷試験を 1 つの IP から行うと、注文は 1 分に 30 件、商品一覧は 120 件を超えた時点で 429 になります。負荷試験の結果を取るときは、上限を超えた 429 の数を別に記録してください。
- 認証情報や実際の Cloud Run の URL、データベースの接続情報はリポジトリに書かない。
