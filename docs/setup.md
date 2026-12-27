# セットアップ

リポジトリをクローンしてから、ローカルでアプリを起動し、テストを実行するまでの手順です。

## 前提

- Rust（edition 2024。`Cargo.toml` の `rust-version` は 1.99 以上）
- Supabase CLI（ローカルの PostgreSQL を起動するために使う）
- PostgreSQL は手元にインストールしなくても、Supabase CLI が用意します
- Betterleaks 1.10.1 を入れるための Go 1.26 以降（Git フックで使う）

以下は Apple Silicon の Mac（macOS 14 以降）向けの手順です。実験機能を使う構成で、Supabase CLI 3.5.0 と PostgreSQL 17.12 で動作を確認しています。Linux の対応条件は [Supabase 公式ガイド](https://supabase.com/docs/guides/local-development/docker-and-native-runtimes) で確認できます。

## 1. クローンする

```sh
git clone https://github.com/k98a73/fresh-latch.git
cd fresh-latch
```

## 2. Supabase CLI を入れる

Homebrew を使ってインストールします。

```sh
brew install supabase/tap/supabase
```

## 3. データベースを起動する

fresh-latch のフォルダ（`Cargo.toml` がある場所）で次を実行します。初回は PostgreSQL のダウンロードに時間がかかります。

```sh
supabase start --runtime native --preparation on-demand
supabase status --env --output-format text
```

表示された `DB_URL` の値が、アプリからデータベースにつなぐための接続先です。接続先に含まれるポート番号（`127.0.0.1:` の後ろの数字）は Supabase が割り当てます。自分の端末に表示された値を使ってください。

## 4. 開発用の設定を作る

`.env` はアプリの設定ファイルです。まだなければ、`.env.example` からコピーして作ります。

```sh
cp .env.example .env
```

`.env` を開き、次の 2 つを設定します。

- `DB_CONNECTION=postgres`
- `DATABASE_URL=` の右側に、手順 3 で確認した `DB_URL` の値
- 任意で `DB_MAX_CONNECTIONS`（1 インスタンスあたりの DB 接続数の上限。省略時は 10）。本番の値 3 と、その理由は [デプロイ](deployment.md) の「DB 接続の予算」を参照
- 任意で `MOCK_PAYMENT_ENABLED`（モック決済を受け付けるか。省略時は `APP_ENV` が `local` か `testing` のときだけ有効。本番は無効のまま）
- 任意で `RATE_LIMIT_ENABLED`（公開 API の IP ごとのレート制限を適用するか。省略時は `true`。負荷試験などの検証用環境だけ `false` にし、本番では設定しない。[API リファレンス](api.md#レート制限)）

`.env` には秘密情報を書きます。Git には含めず、値を共有しないでください。

公開環境では `APP_DEBUG=false` を設定します。詳細なエラー応答が必要な場合は、ローカル開発時に限り `.env` で `APP_DEBUG=true` を設定できます。

`.env` の `APP_KEY` が空なら、次のコマンドでアプリ用の暗号化キーを作ります。

```sh
cargo run -- key:generate
```

最後に、開発用データベースに必要なテーブルを作ります。

```sh
cargo run -- migrate
```

## 5. テスト用のデータベースを用意する

テストはデータを書き換えるので、開発用のデータとは別のデータベースを使います。テスト用のデータベースは、ローカルの Supabase 環境ごとに一度だけ作成します。

```sh
supabase db query 'CREATE DATABASE fresh_latch_test;'
```

`.env.testing` を作り、`DB_CONNECTION=postgres` と `DATABASE_URL` を設定します。接続先は `.env` と同じ値を使い、末尾の `/postgres` だけを `/fresh_latch_test` に変えます。`cargo test` はこのテスト用の設定を読み込みます。

## 6. 起動とテストを確認する

```sh
cargo run
cargo test
```

## 普段の使い方

| やりたいこと | コマンド |
| --- | --- |
| Mac の再起動後などにデータベースを起動する | `supabase start --runtime native --preparation on-demand` |
| アプリを起動する | `cargo run` |
| 期限切れの確保を解放する（1 回で最大 100 件） | `cargo run -- orders:release-expired-holds` |
| テーブル定義の変更を開発用データベースに反映する | `cargo run -- migrate` |
| テストを実行する | `cargo test` |
| データを残したままデータベースを止める | `supabase stop` |

`cargo run -- orders:release-expired-holds` は 1 回の実行で最大 100 件まで解放します。実行時に「More expired orders may remain.」の警告が出なくなるまで、コマンドを繰り返し実行してください。

## 開発時のチェック

クローンしたら、Rust のチェックに使うツールと Betterleaks 1.10.1 をインストールし、Git フックを有効にします。Git フックは、コミットやプッシュの前にチェックを自動で実行する仕組みです。この設定はクローンごとに一度行います。

`go install` には Go 1.26 以降が必要です。Go がコマンドをインストールするフォルダを `PATH` に追加しておくと、ターミナルから `betterleaks` を実行できます。

```sh
rustup component add rustfmt clippy
go install github.com/betterleaks/betterleaks@v1.10.1
git config --local core.hooksPath .githooks
```

- `cargo fmt` で Rust コードの書式を整えます。コミット前の `pre-commit` は、書式と、コミットに含める変更の余分な空白などを確認します。Betterleaks で、変更に秘密情報が含まれていないかも調べます。
- プッシュ前の `pre-push` は、手元のコードに `cargo clippy --all-targets -- -D warnings` を実行します。Betterleaks で、プッシュするブランチやタグからたどれるコミット履歴も調べます。
- 手動で確認するときは、次のコマンドを実行します。

  ```sh
  cargo fmt --check
  cargo clippy --all-targets -- -D warnings
  cargo test
  ```

- GitHub の Push Protection は、対応する秘密情報を含むプッシュを受理する前にブロックします。
- GitHub Actions は、rustfmt と Clippy のチェック、cargo-deny による依存関係ポリシーのチェック（`deny.toml`）、PostgreSQL を使ったテストを実行します。プルリクエストでは、Betterleaks がベースブランチに含まれていないコミットを検査し、見つけた秘密情報の値を伏せて報告します。

Git フックを回避するための `--no-verify` は使わないでください。失敗の原因を直します。

## 次に読むもの

- [API リファレンス](api.md)：動作確認に使うエンドポイント
- [検証](verification.md)：テストと負荷試験の範囲
- [デプロイ](deployment.md)：Cloud Run への公開手順
- [pstack の使い方](../.agents/pstack/README.md)：Claude Code で設計・実装・検証を進めるときに参照するスキル集
