-- K98-55: 在庫の不変条件を一貫したスナップショット上で確認する。
--
-- 確認する式（商品ごと）:
--   stock >= 0
--   initial_stock + injected = stock + (pending の数量合計) + (confirmed の数量合計)
--
-- failed と expired は集計から除く（在庫は Release 済みのため）。
-- 期限切れでもバッチ未処理の pending は集計に含める。
--
-- 使い方:
--   1. 下の ledger の VALUES を、試験で扱った商品ごとの記録値に置き換える。
--        initial_stock: 試験開始前の stock（GET /admin/products で記録）
--        injected:      試験中に POST /admin/products/{id}/stock で投入した数量の合計
--   2. 実行する:
--        psql "$DATABASE_URL" -v ON_ERROR_STOP=1 -f k6/verify-invariant.sql
--
-- 各段階の引当・決済の後と、期限切れ Release の後に実行する。
-- 結果の balanced と stock_non_negative がすべて true であることを確認する。

BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY;

WITH ledger (product_id, initial_stock, injected) AS (
    VALUES
        (1::bigint, 0::bigint, 0::bigint) -- 記録値に置き換える
),
held AS (
    SELECT oi.product_id, SUM(oi.quantity)::bigint AS quantity
    FROM order_items oi
    JOIN orders o ON o.id = oi.order_id
    WHERE o.status = 'pending'
    GROUP BY oi.product_id
),
confirmed AS (
    SELECT oi.product_id, SUM(oi.quantity)::bigint AS quantity
    FROM order_items oi
    JOIN orders o ON o.id = oi.order_id
    WHERE o.status = 'confirmed'
    GROUP BY oi.product_id
)
-- LEFT JOIN にして、ledger に書いた product_id が存在しない場合も行に残す。
-- その行は stock が NULL になり、stock_non_negative と balanced は false になる。
SELECT
    l.product_id,
    p.stock,
    l.initial_stock + l.injected AS total_injected,
    COALESCE(h.quantity, 0) AS pending_quantity,
    COALESCE(c.quantity, 0) AS confirmed_quantity,
    COALESCE(p.stock >= 0, false) AS stock_non_negative,
    COALESCE(
        l.initial_stock + l.injected
            = p.stock + COALESCE(h.quantity, 0) + COALESCE(c.quantity, 0),
        false
    ) AS balanced
FROM ledger l
LEFT JOIN products p ON p.id = l.product_id
LEFT JOIN held h ON h.product_id = l.product_id
LEFT JOIN confirmed c ON c.product_id = l.product_id
ORDER BY l.product_id;

-- 注文明細を持たない注文がないことを確認する（0 件であること）。
SELECT COUNT(*) AS orders_without_items
FROM orders o
WHERE NOT EXISTS (SELECT 1 FROM order_items oi WHERE oi.order_id = o.id);

COMMIT;
