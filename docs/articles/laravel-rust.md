# Laravel Rust

Laravel Rust(laravel-rust クレート / Laravel CLI)関連の作業記録。技術記事化のための素材メモ。

## フレームワーク選定とスキャフォールドの記録

食品販売 API(在庫超過販売なしの実証)を Laravel Rust で構築するにあたり、選定・セットアップ・不要機能の削減を行ったときの記録。

### 背景

- 要件: API のみ(フロントなし)、先着順販売、模擬決済、ゲスト購入、並行購入でも oversell しないこと
- フレームワークは Laravel Rust(laravel.com/rust/docs にある公式フレームワーク)を採用
- 実際に導入したのは laravel-rust 0.2.0(内部は axum 0.8 / sqlx 0.9)、Rust 1.99+ が必要

### 全体の流れ

1. フレームワーク候補の比較(Axum+SQLx / Loco / Laravel Rust)
2. rustup で Rust 1.100.1、Laravel CLI 0.5.0 をインストール
3. `laravel new --rust` でスキャフォールド作成 → リポジトリ直下に展開(README/LICENSE は温存、.gitignore は統合)
4. API のみの要件に合わせてフロントエンド・未使用機能を大量に削減
5. `cargo check` / `laravel route:list` / サーバー起動で動作確認

### ハマりポイントと解決(記事の核)

#### 1. 存在自体を知らないと「存在しない」と言い切ってしまう

エージェントが当初「Laravel Rust というフレームワークは存在しない」と回答し、ユーザーに「laravel.com/rust/docs にある」と訂正された。
原因: 知識カットオフより後に登場したフレームワーク。
解決: 公式ドキュメントを確認して評価を更新。新しめのフレームワークは「存在しない」と断言せず一次情報を当たる。

#### 2. スキャフォールドがフルスタック前提で、API だけにするのに大掛かりな削減が必要

`laravel new --rust` は Inertia + React + Tailwind + Vite 込みで、認証土台・Redis・SQS・ブロードキャスト等も入る。削除したもの:

- Inertia / React / Tailwind / Vite / TypeScript 一式、`HandleInertiaRequests` ミドルウェア、web ルート
- laravel-rust の `inertia` / `minijinja` フィーチャー(default-features 無効化)
- Redis・SQS フィーチャーと env 設定(aws-sdk の大きな依存ツリーが消えた)
- ブロードキャスト/WebSocket、User モデルと users/sessions テーブル、デモコード一式

ポイント: feature フラグと env 設定・CI ジョブ・`.agents/skills/` まで波及する。削減はコミット前に完結させると履歴がきれい。

#### 3. OpenAPI 生成がビルトインでない

Laravel Rust には OpenAPI 自動生成が見当たらず、`openapi.yaml` は手書きでメンテナンスしている(Axum+utoipa 構成なら自動生成できた点はトレードオフ)。

### 良かった点

- **悲観ロックのプリミティブが揃っている**: クエリビルダに `lock_for_update` / `shared_lock` / `skip_locked` / `no_wait`、`db::transaction` でトランザクション制御可能。「在庫超過販売なし」は条件付き UPDATE + トランザクションで素直に実装できた
- **クレート内に Markdown ドキュメント同梱**(`~/.cargo/registry/.../laravel-rust-0.2.0/docs/*.md`): モデル・バリデーション等の正確な仕様をオフラインで引ける
- **スキャフォールドに `.agents/skills/` の開発スキル 8 本が付属**: フレームワーク固有の書き方をエージェントが参照できる
- バリデーション(`#[laravel::input]` + `#[validate]`)、マイグレーション、タスクスケジューリングが内蔵で Rails/Laravel 的な DX

### 悪かった点・注意点

- **0.x のベータ版**: 1.0 まで破壊的変更があり得ると公式明記。つまずいたときの記事・Issue が少ない
- スキャフォールドの削減コスト(上記 2)
- OpenAPI 手書き管理(上記 3)

## 実装・検証で詰まった記録

在庫追加の `i32::MAX` ガードやバリデーションメッセージで実際に詰まった点の記録。

### ハマりポイントと解決

#### 1. バリデーションエラーの文言がフレームワーク固有でテストが落ちた

`POST /orders` のテストで「`items.0` はオブジェクト必須」と期待したが、実際のレスポンスは `"The items.0 field must be an array."`。同様に複数エラー時の `message` は `"The email field must be a valid email address. (and 1 more error)"` のように先頭エラー+件数サマリ形式になる。
原因: Laravel(PHP)と同じ雰囲気でメッセージ文言を想像して書いた。
解決: 実際の 422 レスポンスの `errors` オブジェクトを確認して、テストは `errors.<field>` の内容アサートに寄せる。`message` の完全一致でなく構造で見る。

#### 2. 在庫追加で PostgreSQL integer 上限(i32::MAX)を超えないよう弾く必要があった

`stock` カラムは `i32`。`stock + quantity` が `i32::MAX` を超えると DB 側でオーバーフローするため、アプリ側で `stock <= i32::MAX - quantity` をガードし、超過時は 409 を返す設計にした。
ポイント: この仕様は TLA+ / TLC でモデル検査済み(`NoDatabaseOverflow` 違反なし、13 distinct states)。形式検証スキル(`verify-stock-addition-formally`)として残してある。

#### 3. ローカル検証用 PostgreSQL の用意

検証スキルでは Supabase CLI キャッシュの PG バイナリ(17.12)を使い、journey ごとに新規クラスタを `initdb` して独立環境で検証する方式にした。`/up`(ヘルス)と `/api/version`(ロック済み laravel-rust バージョンの corroborate)が doctor として使える。

### 記事化するときの切り口候補

- 「Laravel が Rust で出た」話 + API のみ構成にする削減作業の実録
- 在庫超過販売なしを「フレームワークではなく SQL とトランザクションで実現する」設計判断
- ベータ版フレームワークのドキュメントがクレート同梱で助かった話
- 422 レスポンス構造(`errors` オブジェクトとサマリ `message`)の実態

### 掲載時の注意

- APP_KEY・DB パスワード等の env 値は載せない
- バージョン番号(laravel-rust 0.2.0 等)は掲載時に再確認する

## `refresh_database` のテストでは、並行テストが DB 上で競合しない

`task::map` で複数のリクエストやトランザクションを同時に走らせても、テスト内では全員が同じ PostgreSQL 接続を使う。`SELECT pg_backend_pid()` を各トランザクションで実行すると、すべて同じ値になった。行ロックを外した実装でも並行テストが成功し、テストがロックを検証していないことに気づいた。

行ロックや分離レベルに依存する挙動は、使い捨てのデータベースを作り、`refresh_database` を付けないアプリから接続して確かめる。最初に `pg_backend_pid()` が別々の値になることを確認する。

この方法は `tests/support/mod.rs` にまとめた。`race_app` が使い捨てのデータベースを作って `migrate --force` する。`contend` は対象の行を先に `FOR UPDATE` でロックし、必要な数の別々の接続が `wait_event_type = 'Lock'` になってから解放する。同時に送るだけではタイミングしだいで直列に終わるが、この方法なら毎回同じ競合になる。

`pg_stat_activity` はトランザクション内で最初に読んだ内容が固定される。同じトランザクションでポーリングするときは、毎回 `pg_stat_clear_snapshot()` を呼ぶ。

## 複製した checkout のビルドが、元の成果物を上書きする

症状: ロックを外して試すためにリポジトリを別のフォルダへ複製してテストした後、元のフォルダのテストが全部 `127.0.0.1:5432` への接続拒否で失敗した。

原因: `.cargo/config.toml` の `build-dir` は checkout の間で共有される。複製側の成果物が元の成果物を上書きし、削除済みの複製フォルダを指す `CARGO_MANIFEST_DIR` が埋め込まれたまま再利用された。そのため `.env.testing` を読めなかった。複製側で変更したコードも、元のテストに混ざりうる。

解決: `cargo clean -p fresh-latch` で作り直す。複製して試すときは、`CARGO_BUILD_BUILD_DIR` で出力先を分ける。

## 公開 API のレート制限と冪等性キーを足した記録

Throttle と Idempotency-Key を既存の laravel-rust アプリに足したときの作業記録。

### 背景

- 公開 API に `Throttle` を付け、在庫追加の API に `Idempotency-Key` を付けた。
- 本番は Cloud Run の複数インスタンス（`--max=2`）で動く。

### 全体の流れ

1. `Throttle::per_minute(n).bucket("...")` を公開ルートごとに付ける。
2. テストで 429 と `Retry-After` を確かめる。
3. 在庫追加の冪等性を、商品の行ロックの中で `stock_addition_keys` テーブルを見て判定する。

### ハマりポイントと解決（記事の核）

#### 1. 既定のキャッシュストアがインスタンスごとのメモリだった

症状: 本番では `CACHE_STORE` を設定していないので、レート制限のカウントがインスタンスごとに分かれ、上限が 2 倍近くまで効かない。
原因: laravel-rust の `CACHE_STORE` の既定は `memory`。`Throttle` も `rate_limit` も既定のストアを使う。
解決: `with_config` で、`CACHE_STORE` が未設定のときだけ既定を `database` にした（`src/app.rs`）。Cloud Run の設定は変えていない。

#### 2. Cloud Run の裏で全員が同じ IP になる

症状: 信頼するプロキシを指定していないと、`request.ip()` が Cloud Run のフロントの IP になり、全購入者が同じ枠を使う。
原因: `X-Forwarded-For` は、信頼したプロキシからの要求でないと無視される。
解決: `middleware.trust_proxies(["*"])`。Cloud Run のフロントが最後に付ける IP を採る。

#### 3. テストの setup が上限に当たる

症状: 1 つのテストで 101 件の注文を作ると、2 件目以降の 429 でテストが失敗する。
原因: テストの要求は同じ `127.0.0.1` から来る。
解決: `with_ip` で注文ごとに別の IP を使う。上限の検査は専用のテストファイルに分けた。

#### 4. 本番の環境を模したテストで DB が空のまま

症状: `APP_ENV=production` のテストで `relation "orders" does not exist`。
原因: `refresh_database` は `APP_ENV=testing` のアプリでだけ使える。
解決: 本番の既定を確かめるテストは DB に触れない（403 は注文を調べる前に返る）。有効化のテストだけ `configure_without_refresh` と `migrate --force` を使う。複数のテストが同時に `migrate` すると衝突するので、migrate を走らせるのは 1 つのテストだけにした。

#### 5. `Request` を引数に置くとハンドラーが登録できない

症状: `Valid<T>` と `Request` を併用すると「this function can't handle requests」。
原因: 本文を読む引数（`Valid`、`ValidRequest`、`Json`、`Request`）は最後の引数でなければならない。
解決: `ValidRequest<T>` にして `input.request().header(...)` でヘッダーを読む。

### 後片付け

- 本番の Cloud Run に `MOCK_PAYMENT_ENABLED` を設定しない限り、モック決済は 403 になる。
- 負荷試験を 1 つの IP から行うと、レート制限の 429 が出る。

### 記事化するときの切り口候補

- 既定値が `memory` のキャッシュを、複数インスタンスで共有させる方法
- 信頼するプロキシを `*` にする判断と、そのリスク

### 掲載時の注意

- 実際の DB の接続情報やプロジェクト ID は載せない
