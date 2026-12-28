# 検証

fresh-latch は、在庫の不変条件（[設計](design.md) を参照）を、複数の方法で確かめています。この文書は、各方法で何を確認しているか、何を確認していないかを示します。

## 確認の一覧

| 方法 | 確認すること | 実行の場所 | 状態 |
| --- | --- | --- | --- |
| Rust の自動テスト | API の振る舞い、並行注文での超過販売の有無 | ローカル、GitHub Actions（PostgreSQL） | CI で実行 |
| k6 負荷試験 | 注文から決済までの流れと在庫の不変条件 | 手動（ローカルの release ビルドと PostgreSQL 16 で実施。Cloud Run では未実施） | ローカルで同時 2,500 購入者まで実施。結果は [検証レポート](verification-report.md) |
| TLA+ モデル検査 | 在庫の加算上限（`NoDatabaseOverflow`、`ReleaseFits`）の並行処理での性質 | 手動（Java と TLA+ ツールが必要） | 手順あり |
| Anneal 形式検証 | 在庫の加算上限の判定関数が、Lean の仕様どおりか | GitHub Actions（Linux のみ） | CI の Anneal ジョブは成功（receipt は未確認） |
| DB 接続の予算 | ロール接続上限 15 で模擬した 2〜4 インスタンスで、接続超過の 500 の有無と接続数の最大値 | 手動（手元の PostgreSQL） | 結果あり（下の 5） |

## 1. Rust の自動テスト

`tests/` に HTTP のテストがあります。テストは実際の PostgreSQL のテスト用データベースを使い、データベースをモックしません。（手順は [セットアップ](setup.md) を参照）

主なテストは次のとおりです。

- 注文：正常系、数量の境界（上限ちょうど、上限超過、0 以下）、入力の型・形式の不正、メールアドレスの検証、重複する商品、50 件超の明細
- 複数商品の注文：一部の商品が不足したときに、ほかの商品の在庫が戻ること（ロールバック）
- 並行性：同じ在庫へ複数の注文を同時に入れても、在庫を超えて確保されないこと（`concurrent_checkouts_never_oversell_the_stock`）、複数商品の注文でも同じことが成り立つこと（`concurrent_multi_product_checkouts_never_oversell_or_partially_hold`）
- 注文の参照：ID とメールアドレスが一致する場合と、一致しない場合の応答が同じであること
- 期限切れ：期限切れの注文が `expired` になり在庫が戻ること、同じ注文の在庫が 2 回戻らないこと
- 管理 API：API キーがない場合や一致しない場合に 401 を返すこと
- 公開 API のレート制限：ルートごとの上限を超えると 429 と `Retry-After` を返すこと、クライアントごとに数えること、管理 API は対象外であること（`tests/rate_limit.rs`）
- 在庫の追加の冪等性：同じ `Idempotency-Key` の再送で在庫が増えないこと、数量が違う場合は 422、キーは商品ごと、期限がなく時間が経っても同じキーの再送で二重に加算されないこと（`tests/products.rs`）
- メールアドレスの正規化：大文字小文字や前後の空白が違っても同じ注文を参照できること（`tests/orders.rs`）
- モック決済の無効化：無効のときは 403 で注文が変わらないこと、本番の既定で無効なこと（`tests/payments.rs`）

並行性のテストは、`#[laravel::test(app = support::race_app)]` と [tests/support/mod.rs](../tests/support/mod.rs) の `contend` を使います。テスト全体が 1 つのデータベース接続を使う通常の設定では、並行するリクエストが同じ行を競わないため、この設定を使っています。

## 2. k6 による負荷試験

[k6/checkout-load.js](../k6/checkout-load.js) は、商品一覧から注文作成、決済までを再現します。シナリオは次の 4 つです。

- `single`：1 商品への同時注文（在庫が尽きた後の 409 を含む）
- `multi`：2 商品の注文で、一部が不足するときのロールバック
- 未決済の注文（`ABANDON_RATE=1`）：期限切れの解放と、在庫の再引当
- `mixed`：段階的な負荷（1,000、2,500、5,000 の同時購入者）

実行には、モック決済が有効な環境（`APP_ENV` が `local` か `testing`、または `MOCK_PAYMENT_ENABLED=true`）を使います。本番では決済が 403 になるため、本番に対して実行しません。検証用環境では `RATE_LIMIT_ENABLED=false` も設定します。設定しないと、1 つの IP から負荷をかけたときに 429（レート制限）が出て、在庫が尽きる前に試験が止まります。429 と決済の 403 は想定内として `rate_limited` と `payment_disabled` に数え、`unexpected_errors` には入れません（[k6/README.md](../k6/README.md) の 2-5）。

各段階の後、[k6/verify-invariant.sql](../k6/verify-invariant.sql) で商品ごとに不変条件を確かめます。判定基準は、`stock_non_negative` が真であること、`balanced` が真であること（初期在庫と投入数の合計が、販売可能数と確保中・確定済みの数量の合計に等しい）、`orders_without_items` が 0 であることです。`ledger` に書いた `product_id` が商品として存在しない場合、その行の `stock` は空（NULL）になり、`stock_non_negative` と `balanced` は偽になります。記入ミスもこの判定で失敗します。

詳しい手順と記録の項目は [k6/README.md](../k6/README.md) にあります。

### 実施結果

ローカル環境（release ビルドのサーバー、PostgreSQL 16、k6 v1.4.2 を同じ 4 vCPU のホストで実行）で、単一商品の在庫競合、複数商品のロールバック、期限切れの解放、同時 100・250・1,000・2,500 購入者の混合負荷を実施しました。各段階の数値と不変条件 SQL の結果は [検証レポート](verification-report.md) にまとめています。

### 確認できていないこと

- 本番と同じ Cloud Run 環境での結果は含めていません。ローカルの数値は、本番の性能を示すものではありません。
- 同時 5,000 購入者の段階は実施していません。2,500 購入者の段階で、注文作成の p(95) がしきい値を超えたためです（理由は検証レポートを参照）。
- 手順の p(95) のしきい値（1,000 ms）と、エラー率のしきい値（1%）は暫定値です。
- 本番環境の性能について、数値で保証するものではありません。
- このPRの在庫変更（在庫の追加の冪等性キー、期限切れの一括解放の上限）について、k6 の負荷試験の結果はまだ取得していません。このPRの変更を含む状態での負荷試験の証拠はありません。

## 3. TLA+ によるモデル検査

[.agents/skills/verify-stock-addition-formally](../.agents/skills/verify-stock-addition-formally/SKILL.md) に、在庫の加算を並行に行うときのモデル（TLA+）があります。TLC 1.7.4 で実行すると、`NoDatabaseOverflow` と `ReleaseFits` の 2 つの性質を確かめます。このスキルの記述では、正常に終わったときの探索状態は 25 個です。

このモデルが確かめるのは、在庫の加算に関する上限の性質です。注文の確保や決済の全体を確かめるものではありません。

モデル（[scripts/StockAddition.tla](../.agents/skills/verify-stock-addition-formally/scripts/StockAddition.tla)）は、`Idempotency-Key` の replay 経路を含みません。

- 理由：モデルには鍵がなく、再送は抽象化して扱っています。`POST /admin/products/{product_id}/stock` の replay（同じキーと数量の再送は在庫を変えずに 204 を返す）は、在庫の状態を変えない経路なので、このモデルの対象から外しています（PR #18 の本文の記載どおり）。
- 残るリスク（未検査）：同じキーの再送が `products.stock` や `held` を変える経路がないことは、このモデルでは確かめていません。キーの記録と在庫の加算が同じトランザクションにあることも、モデルでは確かめていません。`product_stock.rs` の該当処理を変えたときは、このモデルを更新するまで、その経路の安全性は未検査のままです。

## 4. Anneal による形式検証（試作）

[verification/anneal/](../verification/anneal/) に、在庫の加算上限を判定する Rust 関数 `stock_addition_fits` の仕様（`proof/Spec.lean`）を置いています。Anneal は、この Rust 関数が仕様を満たすことを検証するツールです。

現状の注意点は次のとおりです。

- `proof/Proof.lean` に、`stock_addition_fits` の証明（`verify` 定理）を書いています。PR の head では [Anneal ワークフロー](../.github/workflows/anneal.yml) の `Verify Stock Addition model` ジョブが成功し、ログの検証カードに `VERIFIED (SCOPED)` と `0 sorry` が出ました。人が確認できる根拠は、このログの検証カードです。
- Anneal は Stage 0 ALPHA（experimental）です。検証カードは、MIR の意味論が experimental（pointer-free）であることを CAVEAT として報告しています。
- 信頼の前提（TCB）は 4 件です。コンパイラの取り込みが正しいこと、experimental な MIR 意味論、Lean カーネルと採用済みの基盤、コンパイラと検証環境が壊れていないことです。検証カードの Deferred は 2 項目で、レビュー面の完全な報告と、ソースからデプロイ済みバイナリへの対応です。
- この検証は、`stock_addition_fits` という純粋な関数だけを対象にしています。HTTP ハンドラーの SQL、PostgreSQL の `products.stock` の型、並行処理は対象外です。
- Anneal のツールチェーンは x86-64 Linux（glibc）だけで動きます。macOS では実行できません。
- 検証用のクレートは、アプリケーションのワークスペースに含まれていません。ルートの `cargo test` には含まれません。
- 単体テストは `cd verification/anneal && cargo test` で実行できます。

そのため、この検証を「証明済み」とは書きません。言えるのは、alpha 版の Anneal が `stock_addition_fits` を `proof/Spec.lean` の仕様どおりと CI で機械検査した、という範囲までです。対象は上記の純粋関数だけで、本番の証明ではありません。

## 5. DB 接続の予算（手元での確認）

本番は Supabase の session mode（`pool_size` 15）に接続し、Cloud Run のインスタンス上限は 2 にしています。1 インスタンスの `DB_MAX_CONNECTIONS` は 3 です（[デプロイ](deployment.md) の「DB 接続の予算」）。この設定を手元で確かめた結果を記録します。

### 方法

- PostgreSQL 17.12（Supabase CLI のキャッシュ版）を、テスト用の空のクラスタで起動しました。Supabase のローカル環境は使っていません。
- `CREATE ROLE ... LOGIN CONNECTION LIMIT 15` の検証用ロールを作り、`pool_size` 15 を模擬しました。
- release ビルドのアプリを、別々のポートで 2〜4 プロセス起動しました。
- k6 の `mixed` シナリオを全インスタンスに同時に当てました（各インスタンスに同時購入者 80）。`pg_stat_activity` でロールの接続数を 0.2 秒ごとに数えました。
- 終了後、[k6/verify-invariant.sql](../k6/verify-invariant.sql) を商品 3 件に対して実行しました（初期在庫 0、投入 200,000）。

### 結果

| 条件 | インスタンス数 | 理論上の接続数（台数 × `DB_MAX_CONNECTIONS`） | リクエスト数 | 5xx | 接続数の最大 | 不変条件 |
| --- | --- | --- | --- | --- | --- | --- |
| 10 × 2（既定） | 2 | 20 | 35,107 | 14 | 15（上限に到達） | 3 商品とも `balanced`、`stock_non_negative` |
| 6 × 2（前の設定） | 2 | 12 | 34,833 | 0 | 12 | 同上 |
| 4 × 2（前の設定） | 2 | 8 | 34,984 | 0 | 8 | 同上 |
| 4 × 3（超過を想定） | 3 | 12 | 52,291 | 0 | 12 | 同上 |
| 4 × 4（超過を想定） | 4 | 16 | 69,568 | 169 | 15（上限に到達） | 同上 |
| 3 × 2（現在の設定） | 2 | 6 | 34,088 | 0 | 6 | 3 商品とも `balanced`、`stock_non_negative` |
| 3 × 4（現在の設定を 4 台に） | 4 | 12 | 69,745 | 0 | 12 | 同上 |

- 10 × 2 と 4 × 4 で出た 5xx は、すべて `too many connections for role "fl_pool15"`（接続を取得できなかったことを示す `ERROR` ログ）でした。
- 6 × 2 の結果は、設定を 4 に下げる前の記録として残しています。
- 3 × 2 と 3 × 4 は、設定を 3 に下げた後の再検証です。手順は上の「方法」と同じで、k6 の `mixed` を `STAGE_VUS=80 RAMP=15s HOLD=45s` で各インスタンスに同時に当てました。商品は 1 回の試験ごとに 3 件を作り、初期在庫 0、投入 200,000 としました（同じデータベースで、試験ごとに新しい商品を使っています）。
  - 3 × 2：k6 の 2 プロセスの合計 34,088 リクエストで、`unexpected_errors` は 0.00%、`create_order` の p(95) は 17.9 ms と 20.9 ms でした。インスタンスのログには `too many connections` もエラーも出ていません。接続数の最大は 6 でした。
  - 3 × 4：k6 の 4 プロセスの合計 69,745 リクエストで、`unexpected_errors` は 0.00%、`create_order` の p(95) は 4.8〜5.7 ms でした。ログにもエラーは出ていません。接続数の最大は 12 でした。
  - 2 つの試験とも、3 商品の不変条件 SQL は `balanced` と `stock_non_negative` が `t` でした。
  - 2 つの試験の p(95) は、試験ごとに差があります。理由は確かめていません。手元の値であり、本番の性能を示すものではありません。
  - k6 の出力には `http_5xx_errors` の行がありませんでした。5xx は 0 件と読みます。
- 各条件とも、インスタンスごとの同時購入者は 80 です。120 並行で 6 × 2 を流したときも 5xx は 0 件でした（39,096 リクエスト、接続数の最大 12）。接続待ち（既定 30 秒）による 500 は、どの条件でも出ませんでした。
- 6 × 2 の稼働中に `DB_MAX_CONNECTIONS=2` の `migrate` を実行し、成功しました。新規の空のデータベースでも、8 件のマイグレーションが成功しました。負荷中の監視で観測した最大は 12 で、migrate の接続と上限が重なった瞬間は確認できていません（サンプリング 0.2 秒）。

### 本番との違い

- エラー文言が違います。本番は `EMAXCONNSESSION`（Supabase のプーラー）で、ここではロールの接続上限のエラーです。
- ロールの接続上限は、Supabase のプーラーの `pool_size` と同じ仕組みではありません。接続の確立や解放の挙動も違います。
- 本番と RTT が違うため、接続の確立と解放にかかる時間も違います。
- 負荷の規模が小さく、10 × 2 の 5xx 率は約 0.04%（14 / 35,107）です。本番の約 44% とは一致しません。
- Cloud Run のスケールアウト、デプロイ中の新旧の重なり、429 は再現していません。インスタンスは手動で起動した固定台数です。

### 実行の要点

```sh
# ロールと DB（1 回だけ）
CREATE ROLE fl_pool15 LOGIN CONNECTION LIMIT 15;
CREATE DATABASE fl_verify OWNER fl_pool15;

# アプリ（台数分。別ポート。DATABASE_URL は検証用の 127.0.0.1 を明示）
env -i PATH="$PATH" APP_ENV=production APP_DEBUG=false APP_URL=http://127.0.0.1:<port> \
  APP_KEY=<key> LOG_CHANNEL=stderr DB_CONNECTION=postgres DATABASE_URL=<検証用URL> \
  ADMIN_API_KEY=<key> DB_MAX_CONNECTIONS=3 ./fresh-latch serve --host 127.0.0.1 --port <port>

# 負荷（インスタンスごとに 1 プロセス）
BASE_URL=http://127.0.0.1:<port> SCENARIO=mixed PRODUCT_IDS=<ids> STAGE_VUS=80 RAMP=15s HOLD=45s \
  k6 run k6/checkout-load.js
```

- 検証用の鍵、ロール、データベース、起動したプロセスは、検証の後に片付けました。
- 本番の `DATABASE_URL` や Cloud Run には接続していません。

## 確認していないこと

- 本番の性能値（レスポンス時間や同時処理数の上限）
- 6 台以上（18 本）の挙動と、5 台（15 本）に migrate や `psql` などの接続が重なる場合（17 本）の挙動。手元では 4 台までしか試していません
- 負荷試験の結果を使った、同時購入者 5,000 人での動作
- Anneal の receipt の人による確認（CI の Anneal ジョブは成功。receipt は未確認）
- 注文の確保や決済の全体を対象にした形式検証
- 実際の決済やメール配信（これらはモックで、対象外）
