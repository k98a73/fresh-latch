# fresh-latch
注文が同時に入っても、在庫を超えて販売することを防ぐ食品注文APIです。

Codex で設計・実装・検証を進めるときは、リポジトリに同梱した [pstack の使い方](pstack/README.md) を参照してください。

## ローカルでデータベースを使う

fresh-latch は、商品や在庫のデータを PostgreSQL に保存します。開発中は Supabase CLI（コマンドで Supabase を操作するツール）で、自分のPCに PostgreSQL を起動します。この方法は「ネイティブ実行」と呼ばれ、Docker なしで使えます。開発用とテスト用のデータベースは、同じ PostgreSQL の中で分けて使います。

以下は Apple Silicon の Mac（macOS 14 以降）向けの手順です。実験機能を使う構成で、Supabase CLI 3.5.0 と PostgreSQL 17.12 で動作を確認しています。Linux の対応条件も公式ガイドで確認できます。 [Supabase 公式ガイド](https://supabase.com/docs/guides/local-development/docker-and-native-runtimes)

### 1. 初回に Supabase CLI を入れる

Homebrew を使ってインストールします。

```sh
brew install supabase/tap/supabase
```

### 2. データベースを起動する

ターミナルで fresh-latch のフォルダ（`Cargo.toml` がある場所）を開き、次を実行します。初回は PostgreSQL のダウンロードに時間がかかります。

```sh
supabase start --runtime native --preparation on-demand
supabase status --env --output-format text
```

表示された `DB_URL` の値が、アプリからデータベースにつなぐための接続先です。接続先に含まれるポート番号（`127.0.0.1:` の後ろの数字）は Supabase が割り当てます。自分の端末に表示された値を使ってください。

### 3. 初回に開発用の接続先を設定する

`.env` はアプリの設定ファイルです。まだなければ `cp .env.example .env` で作ります。`.env` を開き、`DB_CONNECTION=postgres` と `DATABASE_URL` を設定します。`DATABASE_URL=` の右側には、手順2で確認した `DB_URL` の値を入れます。

公開環境では `APP_DEBUG=false` を設定します。詳細なエラー応答が必要な場合は、ローカル開発時に限り `.env` で `APP_DEBUG=true` を設定できます。

`.env` の `APP_KEY` が空なら、`cargo run -- key:generate` でアプリ用の暗号化キーを作ります。その後、次のコマンドで開発用データベースに必要なテーブルを作ります。

```sh
cargo run -- migrate
```

### 4. テストを使う前に専用の接続先を設定する

テストはデータを書き換えるので、普段の開発データと分けます。テスト用のデータベースは、ローカルの Supabase 環境ごとに一度だけ作成します。

```sh
supabase db query 'CREATE DATABASE fresh_latch_test;'
```

`.env.testing` を作り、`DB_CONNECTION=postgres` と `DATABASE_URL` を設定します。接続先は `.env` と同じ値を使い、末尾の `/postgres` だけを `/fresh_latch_test` に変えます。`cargo test` はこのテスト用の設定を読み込みます。

### 普段の使い方

| やりたいこと | コマンド |
| --- | --- |
| Mac の再起動後などにデータベースを起動する | `supabase start --runtime native --preparation on-demand` |
| アプリを起動する | `cargo run` |
| テーブル定義の変更を開発用データベースに反映する | `cargo run -- migrate` |
| テストを実行する | `cargo test` |
| データを残したままデータベースを止める | `supabase stop` |

## 開発時のチェック

リポジトリをクローンしたら、Rust のチェックに使うツールと Betterleaks 1.10.1 をインストールし、Git フックを有効にします。Git フックは、コミットやプッシュの前にチェックを自動で実行する仕組みです。この設定はクローンごとに一度行います。

`go install` には Go 1.26 以降が必要です。Go がコマンドをインストールするフォルダを `PATH` に追加しておくと、ターミナルから `betterleaks` を実行できます。

```sh
rustup component add rustfmt clippy
go install github.com/betterleaks/betterleaks@v1.10.1
git config --local core.hooksPath .githooks
```

- `cargo fmt` で Rust コードの書式を整えます。コミット前の `pre-commit` は、書式と、コミットに含める変更の余分な空白などを確認します。Betterleaks で、変更に秘密情報が含まれていないかも調べます。
- プッシュ前の `pre-push` は、手元のコードに `cargo clippy --all-targets -- -D warnings` を実行します。Betterleaks で、プッシュするブランチやタグからたどれるコミット履歴も調べます。
- GitHub の Push Protection は、対応する秘密情報を含むプッシュを受理する前にブロックします。
- GitHub Actions は、rustfmt と Clippy のチェック、PostgreSQL を使ったテストを実行します。プルリクエストでは、Betterleaks がベースブランチに含まれていないコミットを検査し、見つけた秘密情報の値を伏せて報告します。
