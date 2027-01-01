# 設計

fresh-latch の設計の要点をまとめます。用語の定義は [用語集](../GLOSSARY.md)、判断の経緯は [ADR](adr/) にあります。

## 不変条件

fresh-latch が守る中心の不変条件は次のとおりです。

> 投入した在庫の総数 = 販売可能数（`products.stock`）+ 確保中（pending）の数量 + 確定済み（confirmed）の数量

この式から、次の 2 つが成り立ちます。

- 販売可能数は負にならない（`products.stock >= 0` の CHECK 制約）
- 確保中と確定済みの数量の合計は、投入した在庫を超えない

在庫は、注文の確保（Hold）で減り、解放（Release）で戻ります。決済の成功では在庫を動かさず、注文の状態だけを `confirmed` にします。在庫の追加は、確保中の数量を含めた上限（`i32::MAX`）を超えないように検査します。

この不変条件は、[k6 の検証 SQL](../k6/verify-invariant.sql) でも商品ごとに確かめられます。

## データモデル

```mermaid
erDiagram
    products ||--o{ order_items : "is ordered as"
    products ||--o{ stock_addition_keys : "receives"
    orders ||--|{ order_items : "has"

    products {
        bigint id PK
        string name
        integer price "円、0以上"
        integer stock "販売可能数、0以上"
        integer per_order_limit "1以上"
        boolean on_sale
    }
    orders {
        bigint id PK
        string email "前後の空白を除き小文字で保存"
        string status "pending / confirmed / failed / expired"
        timestamp expires_at
    }
    stock_addition_keys {
        bigint id PK
        bigint product_id FK
        string idempotency_key "product_id と組で一意。期限なし"
        integer quantity "1以上"
        timestamptz created_at "データベースの時計"
    }
    order_items {
        bigint id PK
        bigint order_id FK
        bigint product_id FK
        integer quantity "1以上"
        integer unit_price "注文時の単価"
    }
```

注文の明細は、注文時の単価（`unit_price`）を保存します。商品の価格を後から変えても、過去の注文の金額は変わりません。

## 注文の状態遷移

```mermaid
stateDiagram-v2
    [*] --> pending: 注文作成（在庫を確保）
    pending --> confirmed: 決済成功（期限内のみ）
    pending --> failed: 決済失敗（在庫を解放）
    pending --> expired: 期限切れ（在庫を解放）
    confirmed --> [*]
    failed --> [*]
    expired --> [*]
```

- 確保（Hold）の期間は 15 分です。
- 決済の処理では、注文の行をロックしてから、データベースの現在時刻で「`pending` かつ期限内」であることを確かめます。期限切れや、解放済みの注文が確定することを防ぎます。（[ADR-0002](adr/0002-failed-payment-releases-hold.md)）
- 期限切れの解放は、`pending` で期限を過ぎた注文を 100 件ずつ処理します。1 回の呼び出しは最大 10 バッチ（`MAX_BATCHES_PER_RELEASE_ALL`）で止まり、残りは次の呼び出し（スケジューラは毎分）で解放します。1 件ずつトランザクションで処理するので、途中で失敗した注文だけを残せます。

## 在庫の確保（同時注文への対策）

注文を作るとき、商品の在庫は次の手順で確保します。

1. 指定された商品を **商品 ID の昇順** に並べる
2. 商品ごとに、販売中であること・1 注文あたりの上限・在庫の 3 つを条件にした `UPDATE` で在庫を減らす
3. 1 件でも対象行が 0 件なら 409 を返し、トランザクション全体をロールバックする
4. すべて成功したら、注文と明細を作る

在庫の確認と減算を 1 つの `UPDATE` 文で行うため、並行する注文が同じ在庫を二重に引き当てません。商品 ID の順序をそろえるので、複数商品の注文同士がロックの取得順の違いでデッドロックすることも防ぎます。詳しくは [ADR-0001](adr/0001-conditional-update-stock-allocation.md) を参照してください。

悲観ロック（`SELECT ... FOR UPDATE` で商品を先に固定する方法）や、アドバイザリーロックによる直列化は、採用しませんでした。ADR に比較の内容を書いています。

## 在庫の追加

管理 API の在庫追加では、商品の行をロックしてから、確保中の数量の合計を含めて上限を超えないかを SQL で確かめます。ロックを先に取るので、追加と並行する注文の確保結果が、判定に反映されます。

`Idempotency-Key` を付けた追加は、同じ商品の行のロックの中で `stock_addition_keys` を確かめます。同じキーと数量の記録があれば在庫は変えずに 204 を返し、数量が違えば 422 を返します。記録がなければ、在庫を増やすのと同じトランザクションでキーを記録します。ロックが商品ごとに直列化するので、同じキーの並行する再送が二重に増えることはありません。在庫の数え方（確保中と確定済みの合計）は変えていません。

### 在庫の減算

管理 API の在庫減算（`POST /admin/products/{product_id}/stock/reductions`）は、商品の行をロックしてから、`products.stock >= quantity` を条件にした `UPDATE` で在庫を減らします。条件を満たさなければ 409 を返し、在庫は変えません。`stock` は販売可能な数だけを表し、確保中・確定済みの数量は含まないため、減算はそれらの数量に触れません。入荷数の誤入力を直すための機能で、在庫の増減の履歴（F-04）は含みません。

### 注文メールの正規化マイグレーションは一方向

`0001_01_01_000009_normalize_orders_email` は、既存の `orders.email` を前後の空白を除き小文字にします。この変換は元に戻せません。元の大文字・空白の情報は消えるため、この移行には逆方向の処理（`down`）がなく、移行の前の状態を復元する手段はありません。切り戻しでは、この移行の前の状態に戻せないことを前提にしてください。

## 公開 API のレート制限

購入者の操作を、ルートごとに IP アドレス単位で制限します。カウントはデータベースのキャッシュ（`cache` テーブル）に置き、Cloud Run の複数インスタンスで同じ数を共有します。`CACHE_STORE` が設定されていなければ `database` を使います。[API リファレンス](api.md#レート制限) に上限の値があります。

## 検証しやすさのための判断

- **Mock Payment**：決済の成否は呼び出し側が指定します。実際の決済は行いません。これにより、決済の失敗と成功の両方を同じ条件で試せます。
- **API キーによる管理 API の保護**：購入者の認証はありません。管理 API は、環境変数のキーとの照合で守ります。キーの比較は一定時間で行います。
- **ゲストの注文参照**：注文 ID とメールアドレスの両方が一致したときだけ参照できます。（[ADR-0003](adr/0003-guest-checkout-order-lookup.md)）

## 対象外

次のことは、現在の設計の範囲外です。

- 購入者の登録やログイン
- 実際の決済と、実際のメール送信（決済はモックで、メールはログに出力）
- 注文の一覧取得
- 注文作成の冪等性キー（在庫の追加だけ `Idempotency-Key` に対応）

## 関連

- [API リファレンス](api.md)
- [検証](verification.md)
- [用語集](../GLOSSARY.md)
- [ADR](adr/)
