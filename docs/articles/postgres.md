# PostgreSQL

PostgreSQL(ローカルでは Supabase CLI の native ランタイム)関連の作業記録。技術記事化のための素材メモ。

<!-- トピックごとに「## <トピック名>」で継ぎ足す。 -->

## 在庫 Release が integer 上限でオーバーフローしうる問題

fresh-latch の `products.stock` は `integer`(i32)。レビューで、Release の `increment` が `i32::MAX` 近傍で例外を起こしうる残課題を確認した。

### 背景

- `POST /orders/{id}/payment`(failure)と今後の期限切れ Release バッチ(K98-52)は、hold 分を `UPDATE products SET stock = stock + n` で戻す
- 在庫追加 API は `stock <= i32::MAX - quantity` を条件にして上限を防いでいるが、hold 中の分は考慮外
- シナリオ: hold 後に admin が stock を `i32::MAX` 近くまで追加 → 決済失敗で Release → `stock + hold数` が i32 を溢れる

### ハマりポイントと解決(記事の核)

#### 1. 「追加側をガードしても Release 側は素通りする」

症状: Postgres の `integer` 算術オーバーフローは例外(整数範囲外エラー)になる。破壊は起きないが、トランザクションがロールバックし、その Order は `failed`/`expired` に遷移できなくなる(hold が消えない)。
原因: 上限ガードが在庫追加側にだけあり、Release の加算は「元々そこから減った分だから必ず戻せる」という暗黙の前提に依存している。その間に admin が stock を増やすと前提が崩れる。
解決(未適用・検討事項): 根本解決は `stock` を `bigint`(i64)にするマイグレーション、または在庫追加の上限判定に未解放 hold を含めるドメイン変更。どちらも `products` スキーマと不変条件の再検証(verify-stock-addition-formally)が要るため、エンドポイント実装チケットの範囲外。

### 後片付け

- 発生には stock を約21億まで追加する必要があり、デモ API 上の現実的リスクは低い。ドメイン判断として残課題にした

## 残り1個の在庫を2接続で同時に引き当てる

記事に載せる最小例として、条件付き `UPDATE` が同じ商品への同時更新をどう処理するかを PostgreSQL 17.12 で追試した。

### 背景

- `READ COMMITTED` の2接続で、在庫を表す整数列が `1` の行から、それぞれ `1` を引く。
- 条件の効果を見るため、練習用のテーブルに在庫下限の `CHECK` 制約は定義しない。

### 全体の流れ

1. 接続 A でトランザクションを開始し、対象行をデクリメントする。まだコミットしない。
2. 接続 B で同じ `UPDATE` を送り、`pg_stat_activity` で B が `Lock` 待ちに入ったことを確認してから A をコミットする。
3. 在庫を1に戻し、`WHERE` に `AND stock >= 1` を加えて繰り返す。

| `WHERE` の在庫条件 | A | B | 最終在庫 |
| --- | --- | --- | --- |
| なし | `UPDATE 1` | `UPDATE 1` | `-1` |
| `stock >= 1` | `UPDATE 1` | `UPDATE 0` | `0` |

### ハマりポイントと解決

#### macOS のサンドボックス内では一時DBを初期化できない

`initdb` が `shmget` の `Operation not permitted` で止まった。キャッシュ済みの PostgreSQL を、共有メモリの利用が許可された環境から `/tmp` の一時ディレクトリと専用 Unix ソケットで起動して再実行した。TCP は待ち受けない設定にした。

### 後片付け

- `pg_ctl stop` で一時DBを停止し、一時ディレクトリを削除した。

### 記事化するときの切り口候補

- 2接続の待ち順を図にして、先行トランザクションのコミット後に `WHERE` が再評価される箇所を示す。 [PostgreSQL 17の公式ドキュメント](https://www.postgresql.org/docs/17/transaction-iso.html#XACT-READ-COMMITTED)

### 掲載時の注意

- この結果の対象は PostgreSQL 上の単一商品の引当。注文APIの証拠には、記事の固定コミット `16e78b6` で別に実行した `cargo test --locked --test orders concurrent_checkouts_never_oversell_the_stock -- --exact` を添える。PostgreSQL 17.12 の専用DBを使い、1件成功した。
- 決済、期限切れの在庫戻しは、対応するテスト結果と対象バージョンを別に示す。

## タイムゾーンなしの列は session の TimeZone で意味が変わる

Hold の期限 `orders.expires_at` は `timestamp without time zone` に UTC の値を保存していた。解放クエリは `timestamptz` を返す `statement_timestamp()` と比較していた。

### ハマりポイントと解決

#### session の TimeZone が UTC でないと期限がずれる

症状: `Asia/Tokyo` の session では、作成直後の pending 注文が解放候補になった。`timestamptz` の値を列へ書くときも session の TimeZone で変換されるため、書き込みもずれ、期限切れの注文を支払えた。
原因: `timestamp` と `timestamptz` の比較や代入では、`timestamp` を session の TimeZone の時刻として扱う。`laravel-rust` は接続時に `SET TIME ZONE 'UTC'` を実行するので、接続後に TimeZone が変わらない限り起きない。
解決: 列を `timestamptz` に変えた。既存の値は `USING expires_at AT TIME ZONE 'UTC'` で UTC として読み替える。解放クエリは変えず、`(status, expires_at)` の索引も使える。

### 記事化するときの切り口候補

- 「UTC で保存しているから安全」が、接続設定という前提に依存している例。
