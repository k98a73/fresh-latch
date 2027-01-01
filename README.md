# fresh-latch

注文が同時に入っても、在庫を超えて販売しない先着順の食品販売 API です。

在庫の数量（確保中の数量と確定済みの数量の合計）が、投入した在庫数を超えないことを、テストと負荷試験で確かめられるように作っています。

## 解決する課題

先着順で数量が限られた商品を売ると、同じ在庫を複数の注文が同時に引き当てて、在庫より多く売れてしまうことがあります（超過販売）。超過販売が起きると、購入後に「欠品のためキャンセル」と連絡する羽目になります。fresh-latch は、購入の時点で在庫を確保し、その後に欠品キャンセルが起きないようにすることを目的にしています。

守りたい不変条件は次のとおりです。

> 確保中（pending）の数量と確定済み（confirmed）の数量の合計は、投入した在庫を超えない

設計の詳細は [設計ドキュメント](docs/design.md) を、検証の範囲は [検証ドキュメント](docs/verification.md)、負荷試験の結果は [検証レポート](docs/verification-report.md) を参照してください。

## API の使い方

購入の流れは、商品の一覧を取得し、注文を作り、決済を記録する 3 段階です。認証は不要で、注文はメールアドレスだけで行います。

例は、ローカルで起動したサーバー（`cargo run`）に対して実行します。商品 1 は、管理 API（`POST /admin/products` と `POST /admin/products/{product_id}/stock`、`X-Admin-API-Key` が必要）で登録し、在庫を追加しておいてください。登録直後の在庫は 0 です。

```sh
# 1. 販売中の商品と販売可能数を取得する
curl -sS http://localhost:8000/products

# 2. 注文を作る（在庫を 15 分間確保する）
curl -sS -X POST http://localhost:8000/orders \
  -H 'Content-Type: application/json' \
  -d '{"email":"buyer@example.com","items":[{"product_id":1,"quantity":2}]}'

# 3. モック決済の結果を記録する（success で確定、failure で在庫を戻す）
curl -sS -X POST http://localhost:8000/orders/<order_id>/payment \
  -H 'Content-Type: application/json' \
  -d '{"email":"buyer@example.com","outcome":"success"}'
```

在庫が足りないと `POST /orders` は 409 を返し、ほかの商品の在庫は減りません。確保後に決済しなかった注文は、15 分後に期限切れとなり在庫が戻ります。本番では Cloud Scheduler が戻しますが、ローカルでは `cargo run -- orders:release-expired-holds` を実行するまで戻りません。詳しいリクエストとエラーの形式は [API リファレンス](docs/api.md) と [OpenAPI 仕様](openapi.yaml) にあります。

## 構成

HTTP のリクエストは laravel-rust のハンドラーが受けます。在庫の確保と決済の処理はハンドラーにあり、期限切れの解放と、確保した在庫を戻す処理はアクションにまとめています。データは PostgreSQL に保存し、在庫の確保は条件付き UPDATE で行います。本番では Cloud Run のサービスが API を提供し、Cloud Scheduler が期限切れの確保の解放エンドポイントを毎分呼び出します。マイグレーションは Cloud Run ジョブで実行します。構成図は [システム構成図](#システム構成図) を参照してください。

## 主な機能

- **商品一覧**: 販売中の商品と、残りの販売可能数を取得する（`GET /products`）
- **注文と在庫の確保**: メールアドレスだけで注文できる。注文すると、在庫を 15 分間確保する（`POST /orders`）
- **注文の参照**: 注文 ID とメールアドレスが一致したときだけ注文内容を返す（`GET /orders/{order_id}`）
- **モック決済**: 成功か失敗かを指定して決済結果を記録する。成功時は注文を確定し、失敗時は在庫を戻す（`POST /orders/{order_id}/payment`）。本番では無効で、`MOCK_PAYMENT_ENABLED` で切り替える
- **公開 API のレート制限**: クライアントごとに 1 分あたりの回数を制限し、超過時は 429 と `Retry-After` を返す
- **期限切れの確保の解放**: 未決済の注文の在庫を、期限後に自動で戻す（`POST /internal/expired-holds/release`、Cloud Scheduler から毎分呼び出し）
- **管理 API**: 商品の登録、在庫の追加、在庫の減算、商品一覧の取得（API キーで保護）。在庫の追加は `Idempotency-Key` で再送の二重追加を防げる。在庫の減算は販売可能な在庫を超えて減らさない

API の一覧とリクエストの詳細は [API リファレンス](docs/api.md) と [OpenAPI 仕様](openapi.yaml) にまとめています。

## 技術スタック

| 分類 | 採用技術 |
| --- | --- |
| 言語 | Rust（edition 2024） |
| フレームワーク | [laravel-rust](https://crates.io/crates/laravel-rust)（Laravel の考え方を Rust で使うためのフレームワーク） |
| データベース | PostgreSQL（開発時は Supabase CLI のネイティブ実行を利用） |
| 実行環境 | Google Cloud Run（サービスとジョブ）、Cloud Scheduler、Secret Manager |
| CI/CD | GitHub Actions（clippy、cargo-deny を含む）、Artifact Registry |
| 検証 | Rust のテスト、k6（負荷試験）、TLA+（並行処理のモデル検査）、Anneal（Rust 関数の形式検証の試作） |

選定の経緯は [設計ドキュメント](docs/design.md) と [ADR](docs/adr/) にまとめています。

## 設計の工夫

- **条件付き UPDATE で在庫を確保する**: 在庫の確認と減算を 1 つの `UPDATE` 文で行い、並行する注文が同じ在庫を二重に引き当てないようにしています。（[ADR-0001](docs/adr/0001-conditional-update-stock-allocation.md)）
- **商品 ID の昇順で更新する**: 複数商品の注文では、商品の行を ID の昇順に更新します。ロックの取得順をそろえ、デッドロックを防いでいます。（[ADR-0001](docs/adr/0001-conditional-update-stock-allocation.md)）
- **注文はすべて確保するか、1 つも確保しないか**: 1 件でも在庫が足りない商品があれば、トランザクション全体をロールバックします。
- **決済の失敗時に在庫をすぐ戻す**: 決済に失敗した注文は `failed` になり、在庫は同じトランザクションで戻ります。（[ADR-0002](docs/adr/0002-failed-payment-releases-hold.md)）
- **確認メールは非同期キューで送る**: 決済成功の確認メールは、注文の確定と同じトランザクションでキューに入れ、queue ワーカーが送ります。メール送信が失敗しても決済の応答は変わりません。
- **注文の参照で購入履歴を漏らさない**: 注文は ID とメールアドレスの両方が一致したときだけ参照できます。メールアドレスだけでは一覧を取得できません。（[ADR-0003](docs/adr/0003-guest-checkout-order-lookup.md)）
- **本番コードの禁止事項を CI で強制する**: 自作クレートの本番コードでは `unwrap`・`expect`・`unsafe` を lint で禁止し、違反は CI の clippy で失敗させます（テストでは許可）。依存クレートの脆弱性、ライセンス、取得元は cargo-deny（[deny.toml](deny.toml)）で検査します。パニックによる予期しない停止や、方針に合わない依存の混入を、レビューに頼らずマージ前に防ぐためです。

## 検証

- **自動テスト**: 注文・決済・期限切れ・管理 API の HTTP テストに加え、同じ在庫へ並行に注文する競合テストを実行します。PostgreSQL の実データベースを使います。
- **負荷試験（k6）**: 注文から決済までの流れを再現し、在庫の不変条件を SQL で確かめる手順を用意しています。（[k6 の手順](k6/README.md)）ローカル環境で実施した段階の結果と不変条件の判定は [検証レポート](docs/verification-report.md) にまとめています。
- **形式的な検証**: TLA+ で並行処理の在庫加算モデルを検査し、Anneal で Rust 関数の仕様を検証する試みを置いています。Anneal（alpha 版）による機械検査は CI の Anneal ジョブで成功しています。対象は純粋関数 1 つだけで、「証明済み」とはしていません。

何を確認でき、何を確認できていないかは [検証ドキュメント](docs/verification.md) に正確に書いています。

## システム構成図

本番環境の実行時構成と、GitHub Actions から Google Cloud へのデプロイ（CI/CD）の流れを図にまとめています。編集元は draw.io 形式の [docs/architecture/fresh-latch.drawio](docs/architecture/fresh-latch.drawio) です（[app.diagrams.net](https://app.diagrams.net/) で開けます）。

### 実行時の構成

![fresh-latch の実行時の構成図。Cloud Run サービス、Cloud Run ジョブ、Secret Manager、Cloud Scheduler、Cloud Monitoring、Supabase PostgreSQL の関係を示す](docs/architecture/fresh-latch-runtime.png)

### CI/CD の流れ

![fresh-latch の CI/CD の流れの図。開発者が GitHub に push し、GitHub Actions の changes、rust、image、deploy ジョブが順に動き、Google Cloud にデプロイする様子を示す](docs/architecture/fresh-latch-cicd.png)

図中の Rust ロゴは Rust Foundation のもので、Creative Commons Attribution（CC BY）ライセンスで提供されています。ロゴは無変更で使用しています。

## ドキュメント

| ドキュメント | 内容 |
| --- | --- |
| [セットアップ](docs/setup.md) | クローンからローカルでの起動、テストまで |
| [デプロイ](docs/deployment.md) | Cloud Run への初回設定、CI/CD、期限切れ確保の失敗アラート、5xx のアラート、切り戻し |
| [API リファレンス](docs/api.md) | 公開 API と管理 API のエンドポイント、リクエスト、レスポンス |
| [OpenAPI 仕様](openapi.yaml) | API の機械可読な仕様 |
| [設計](docs/design.md) | 在庫の不変条件、注文の状態遷移、データモデル、並行処理の設計 |
| [検証](docs/verification.md) | テスト、k6、TLA+、Anneal の範囲と結果 |
| [検証レポート](docs/verification-report.md) | k6 の段階結果、不変条件 SQL の実行結果、次の段階を見送った判断 |
| [k6 負荷試験の手順](k6/README.md) | 負荷試験の実行手順と結果の記録 |
| [ADR（設計判断の記録）](docs/adr/) | 採用した設計と検討した代替案 |
| [用語集](GLOSSARY.md) | 商品、在庫、確保、解放などの用語 |

開発時の作業ルールは [docs/agents/](docs/agents/) にまとめています。Claude Code で作業するときは、[pstack の使い方](.agents/pstack/README.md) も参照してください。

## ライセンス

[MIT License](LICENSE)

外部から取り込んだスキルなどには、それぞれの元のライセンスが適用されます。一覧は [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) にあります。
