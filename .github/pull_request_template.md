## 概要

<!-- 何を、なぜ変えるかを簡潔に。必要に応じて処理フローや状態遷移を添える。 -->

## 変更点

<!-- 主な変更を箇条書きで記載する。 -->

-

## 影響範囲

<!-- 影響する公開 API・管理 API、DB、定期ジョブなどを記載する。
     API 契約を変更した場合は、互換性への影響と OpenAPI 仕様の更新内容を記載する。
     DB 変更がある場合は、マイグレーションと既存データへの影響を記載する。
     切り戻しの可否と、必要な手順や制約を記載する。 -->

## テスト

<!-- 実行したコマンドと結果を記載する。修正の場合は、変更前後の挙動が分かる出力やテスト結果を添える。
     Stock の Hold・確定・Release に影響する場合は、k6 のシナリオと結果を添える。
     投入した在庫数に対して、Hold 中と確定済みの数量の合計が上限を超えないことを確認する。
     複数の商品を含む Order の引当に影響する場合は、一部だけが Hold されないことも確認する。 -->

- [ ] `cargo fmt --check`
- [ ] `cargo clippy --all-targets -- -D warnings`
- [ ] `cargo test`（PostgreSQL）
- [ ] `no-comments`を実行
- [ ] `verify-startform`を実行
- [ ] `verify-submission-validation`を実行
- [ ] `maintain-verification-skill`を実行(更新不要の場合もチェック)
- [ ] `maintain-formal-verification-skill`を実行(更新不要の場合もチェック)
- [ ] `security-audit`を実行

<!-- 該当するチェックを実行し、未実施の項目があれば理由を記載する。 -->

## 関連リンク

<!--
この PR のマージで完了する Linear Issue は、コメントの外に `Closes ISSUE_ID` と記載する。
親仕様や参照先など、ステータスを変更しない Issue は `Relates to ISSUE_ID` と記載する。
ISSUE_ID は実際の ID に置き換える。該当する ADR や k6 検証レポートへのリンクも記載する。
-->
