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
