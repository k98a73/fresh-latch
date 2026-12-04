---
id: "0002"
status: "採用済み"
---

# ADR-0002 Mock Payment の失敗時に Stock を即時 Release する

## 背景

チェックアウトで作成した Order は、Mock Payment を待つ間、`pending` として Stock を Hold する。決済に失敗したときに、同じ Order での再試行に備えて Hold を維持するか、すぐに販売可能な Stock に戻すかを決める必要がある。fresh-latch が実証するのは、Hold 中と確定済みの数量の合計が総投入数を超えないことだ。

## 決定

Mock Payment が失敗したら、Order を `failed` にして Stock を同じトランザクションで Release する。再購入する Guest Buyer は新しい Order を作成する。これにより、`pending` からの遷移先を `confirmed`、`failed`、`expired` の 3 つに保つ。

## 影響

- Release が完了した時点で、ほかの Guest Buyer がその Stock を引き当てられる。
- 決済と期限切れ処理が競合しても、Order の状態遷移は一度だけ成立する。決済は同じトランザクション内で Order のロックを取得し、その後の DB 時刻で、状態が `pending` かつ期限内であることを確認する。これにより、期限に達した Order や Release 済みの Order が確定するのを防ぐ。

## 検討した代替案

- Hold を維持し、同じ Order で決済を再試行できるようにする。再注文の手間は省けるが、決済失敗後も Stock を確保し続ける必要があり、Order の状態管理が複雑になる。

## 関連 ADR

- [ADR-0001 商品 ID 順の条件付き UPDATE で Stock を引き当てる](0001-conditional-update-stock-allocation.md)

## 参考資料

- [先着順の食品販売 API の仕様](https://linear.app/k98a73/issue/K98-45/仕様-先着順の食品販売api-超過販売なしの実証)
