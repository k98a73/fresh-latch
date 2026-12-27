# fresh-latch

## What this codebase does
- 先着順・数量限定の食品販売 API。購入者は認証なしで、メールアドレスだけで注文する。
- 技術: Rust（edition 2024）、laravel-rust 0.4（database-postgres）、PostgreSQL（本番は Supabase）。既定の開発用 DB 設定は src/config/database.rs にある。
- 不変条件: `products.stock` + 確保中（`pending`）+ 確定（`confirmed`）が投入在庫を超えない。
  - 確保: 注文作成は全商品を 1 つのトランザクションで確保する。1 件でも在庫が足りなければ全体をロールバックし、409 を返す。期限は 15 分。
  - 確定: 決済成功で `confirmed` にする。在庫は動かさない。
  - 解放: 決済失敗（`failed`）と期限切れ（`expired`）で `products.stock` に戻す。
- 決済とメール: モック決済（成否は呼び出し側が指定）。確定メール（src/mail.rs の `OrderConfirmed`）は handler 内で同期送信し、docs/api.md ではログ出力のみとされる。
- 本番: Cloud Run サービス `fresh-latch`、Cloud Run ジョブ `fresh-latch-migrate`（マイグレーション）、Cloud Scheduler（毎分呼び出し。docs/api.md と .github/workflows/ci.yml の schedule）、Secret Manager（docs/deployment.md）。
- Ingress（系統ごと）:
  - HTTP・購入者（認証なし。注文は ID とメールで照合）: `GET /products`、`POST /orders`、`GET /orders/{order_id}?email=`、`POST /orders/{order_id}/payment`。src/routes/catalog.rs、src/http/handlers/products.rs、orders.rs、payments.rs。
  - HTTP・管理（`X-Admin-API-Key`）: `GET /admin/products`（no-store）、`POST /admin/products`、`POST /admin/products/{product_id}/stock`。src/routes/catalog.rs、src/http/middleware.rs、src/http/handlers/admin_products.rs、product_stock.rs。
  - HTTP・内部（`X-Scheduler-Key`、docs/api.md で openapi.yaml 外）: `POST /internal/expired-holds/release`。src/routes/catalog.rs、src/http/handlers/expired_holds.rs、src/actions/expired_holds.rs。
  - HTTP・その他（認証なし）: `GET /up`（src/app.rs の health）、`GET /api/version`（src/routes/api.rs。フレームワーク版数を返す）。
  - webhook: なし。決済は同期の `POST /orders/{order_id}/payment`。
  - queue / job: なし。src/events/mod.rs と src/listeners/mod.rs は空で、dispatch もない。jobs テーブルを作るマイグレーションはあるが、利用するコードは見当たらない。
  - cron / scheduler: アプリ内はなし。外部の Cloud Scheduler が毎分 `POST /internal/expired-holds/release` を呼ぶ（docs/api.md、.github/workflows/ci.yml の schedule）。
  - CLI: `orders:release-expired-holds`（src/console/orders.rs、読み込みは src/console/mod.rs）。認証はなく、サーバーと同じ DB 接続が要る。
  - agent tools: なし。

## Auth shape
- `require_admin_key`（src/http/middleware.rs）: admin グループ全体に掛かる。ヘッダー `X-Admin-API-Key` を、環境変数 `ADMIN_API_KEY` を読む `Admin` セクション（src/config/services.rs）と照合する。
- `require_scheduler_key`（同ファイル）: internal グループに掛かる。ヘッダー `X-Scheduler-Key` を、`SCHEDULER_KEY` を読む `Scheduler` セクションと照合する。
- `key_matches`（同ファイル）: 両方の鍵を SHA-256 のダイジェストにし、`subtle::ConstantTimeEq` で比較する。期待値が未設定か空なら、常に false を返す。
- 注文 ID とメールの組: `GET /orders/{order_id}`（`OrderLookup`）と `POST /orders/{order_id}/payment`（`NewPayment` の email）は、両方が一致したときだけ応答する。
- セッション、Cookie、Bearer、JWT は使わない（src では該当コードを grep で確認）。

## Threat model
- 超過販売: 並行する注文同士、および注文と在庫追加が競合する。`orders::store` の条件付き UPDATE と、`product_stock::store` の商品行ロック（`lock_for_update`）が防ぐ。
- 二重解放・未払いの確定: `payments::store` と `expired_holds::release_order` は注文行を `lock_for_update` してから、ステータスと期限を取り直す。`release_held_stock` の呼び出し元はこの 2 か所だけ。
- 管理キーとスケジューラーキー: 環境変数の静的な値だけで守る。アプリにレート制限はない（grep で確認）。
  - 強さは運用任せ。ランダム値を指示しているのは docs/deployment.md の scheduler key だけ。
  - スケジューラーキーが漏れても、解放できるのは期限切れの `pending` だけ。
- 注文の漏えいと不正確定: ID とメールの両方が一致しないと、不存在と同じ `Order not found.` の 404 を返す。
  - ただし、モック決済のため ID とメールを知る者は、期限内の `pending` を `success` で確定でき、`failure` で取り消せる。
  - メールはクエリ文字列に載るので、リクエストログに残り得る（ログ設定は未確認）。
- 可用性: DB 接続数の上限（docs/deployment.md の `DB_MAX_CONNECTIONS` と Supabase の pool_size 15）に制約される。`GET /products` と `GET /admin/products` はページングがない。CORS（src/config/cors.rs）は origins が Any で、対象 paths は `api/*` のみ（一致規則は未確認）。

## Project-specific patterns to flag
- `orders::store`（src/http/handlers/orders.rs）: 確保は `Product::query()` の条件付き `decrement` で、`on_sale`、`per_order_limit`、`stock >= quantity` を同じ UPDATE で判定する。明細は `product.id` 昇順で処理する。述語、順序、トランザクション境界を変えるときは重点的に見る。
  - 条件を満たさない行があれば 0 件となり、トランザクション全体を 409 でロールバックする。
- `product_stock::store`（src/http/handlers/product_stock.rs）: `db::raw!` の SQL が pending 合計を含めた上限を判定し、`i32::MAX - quantity` を使う。SQL 文字列と定数の変更を見る。
- `release_held_stock`（src/actions/expired_holds.rs）: 在庫を戻す関数。呼び出し元は `payments::store` の失敗時と `release_order` の 2 か所で、どちらも注文を `Failed` / `Expired` にした同じトランザクション内にある。新しい呼び出し元は、ステータス確認の後に呼ばれるかを確かめる。
  - 戻す量は注文明細の quantity の合計で、注文が pending の間に 1 回だけ行われる。
- 時計源: `orders::store` は `laravel::now()`（アプリの時計）で `expires_at` を決める。`payments::store` と `release_order` は `clock_timestamp()`（DB）で判定し、候補抽出は `statement_timestamp()` を使う。時計の混在は保有時間のずれになるが、二重解放は注文行のロックと再判定で防がれている。
- `#[validate(anyone)]` の入力型（`NewOrder`、`NewPayment`、`StockAddition`、`NewProduct`）: `anyone` が付いており、認可の判定は入力型ではなく middleware が担う想定（`anyone` の意味は laravel-rust 側で未確認）。middleware のグループ（src/routes/catalog.rs）の外に route を足すと、認可なしで公開される。

## Known false-positives
- `key_matches`: 期待値が未設定、空、空白だけのときに拒否する（常に false）のは fail closed として意図どおり。期待値だけを `trim()` するのは、末尾改行で鍵が一致しなくなるのを防ぐためで、コメントにもある。
- `product_stock::store` の pending だけの合計: confirmed は在庫に戻らないので、`i32::MAX` の上限検査には pending を含めれば足りる（docs/design.md の在庫の追加の節と一致）。
- `db::raw!`（`product_stock::store`）: 埋め込まれるのは `i32` の計算結果だけで、利用者の文字列は入らない。SQL インジェクションではない。
- `PaymentOutcome`（`POST /orders/{order_id}/payment` の `outcome`）: 呼び出し側が成否を指定できるのはモック決済の仕様（docs/api.md、docs/agents/product.md）。実決済に置き換えるときに見直す。
- `admin_products::store` の `create!(Product { ..input })`: `NewProduct` に `stock` がなく、`Product` の `stock` は `#[default]` で 0 になる。登録で在庫を直接指定できないのは仕様（docs/api.md）。
