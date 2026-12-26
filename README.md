# fresh-latch
注文が同時に入っても、在庫を超えて販売することを防ぐ食品注文APIです。

Claude Code で設計・実装・検証を進めるときは、リポジトリに同梱した [pstack の使い方](.agents/pstack/README.md) を参照してください。

## システム構成図

本番環境の実行時構成と、GitHub Actions から Google Cloud へのデプロイ（CI/CD）の流れを図にまとめています。編集元は draw.io 形式の [docs/architecture/fresh-latch.drawio](docs/architecture/fresh-latch.drawio) です（[app.diagrams.net](https://app.diagrams.net/) で開けます）。

### 実行時の構成

![fresh-latch の実行時の構成図。Cloud Run サービス、Cloud Run ジョブ、Secret Manager、Cloud Scheduler、Cloud Monitoring、Supabase PostgreSQL の関係を示す](docs/architecture/fresh-latch-runtime.png)

### CI/CD の流れ

![fresh-latch の CI/CD の流れの図。開発者が GitHub に push し、GitHub Actions の changes、rust、image、deploy ジョブが順に動き、Google Cloud にデプロイする様子を示す](docs/architecture/fresh-latch-cicd.png)

図中の Rust ロゴは Rust Foundation のもので、Creative Commons Attribution（CC BY）ライセンスで提供されています。ロゴは無変更で使用しています。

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

期限切れの仮押さえを解放するコマンド `cargo run -- orders:release-expired-holds` は、1回の実行で最大100件まで解放します。実行時に「More expired orders may remain.」の警告が出なくなるまで、コマンドを繰り返し実行してください。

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

## Cloud Run へのデプロイ

PR と `main` への push で CI の `Rust` ジョブが実行されます。PR がないブランチで CI を動かすときは、Actions タブの **Run workflow** から手動で実行します。GitHub の `main` に対するブランチ保護で **Require status checks to pass before merging** を有効にし、GitHub Actions の `Rust` を必須にすると、fmt・Clippy・テストのいずれかが失敗した PR のマージを止められます。[GitHub のブランチ保護](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches)

`main` への push では、`Rust` ジョブと並列にコンテナをビルドして Artifact Registry に push します。両方が成功すると、そのイメージで Cloud Run Job `fresh-latch-migrate` を実行し、マイグレーションが成功した後に公開サービス `fresh-latch` を更新します。Cloud Run は起動時に `/up` を確認し、GitHub Actions もデプロイ後に `APP_URL` に対して `/up` が HTTP 200 を返すことを確認します。Cloud Scheduler の呼び出し先も `APP_URL` を使います。

### 初回設定

1. Google Cloud プロジェクトで Cloud Run、Artifact Registry、Secret Manager、Cloud Scheduler、IAM、Security Token Service、Service Account Credentials の API を有効にします。同じプロジェクトとリージョンに Artifact Registry の Docker リポジトリを作成します。
2. GitHub Actions 用と Cloud Run の実行用にサービスアカウントを作成します。GitHub Actions 用には対象リポジトリの Artifact Registry Writer、プロジェクトの Cloud Run Admin と Cloud Scheduler Admin、Cloud Run 実行用アカウントに対する Service Account User を付与します。さらに、デプロイ時にスケジューラー用のキーを読むため、後述の `fresh-latch-scheduler-key` に対して GitHub Actions 用アカウントの Secret Accessor を付与します。Workload Identity Federation の GitHub Provider は対象リポジトリの `repository_id`、`refs/heads/main`、`push` イベントに制限し、そのリポジトリの ID に対して GitHub Actions 用アカウントの Workload Identity User を付与します。[Google Cloud の設定手順](https://docs.cloud.google.com/iam/docs/workload-identity-federation-with-deployment-pipelines)
3. `.env.example` に記載した4つのシークレット（`fresh-latch-app-key`、`fresh-latch-database-url`、`fresh-latch-admin-api-key`、`fresh-latch-scheduler-key`）を Secret Manager に作成し、Cloud Run 実行用アカウントにそれぞれの Secret Accessor を付与します。`fresh-latch-scheduler-key` には推測されにくいランダムな値（例: `openssl rand -hex 32`）を使います。データベースは Supabase の直接接続かセッションプーラーの接続先を使い、マイグレーションに必要な権限を持つユーザーを設定します。
4. GitHub Actions の `production` 環境を作成し、デプロイ対象ブランチを `main` に設定します。`.env.example` に記載した Variables を登録します。初回デプロイ前に `APP_URL` を決める場合は、`https://fresh-latch-<project-number>.<region>.run.app` を使えます。`APP_URL` のホストは、アプリに届くホストと一致させてください。`TrustHosts` は `APP_URL` 以外のホストへのリクエストに 400 を返すため、別のホスト（例: `run.app` の URL）から呼ぶと全経路が 400 になります。[Cloud Run のサービス URL](https://docs.cloud.google.com/run/docs/triggering/https-request#deterministic-url)

### 期限切れHoldの解放失敗を通知する（初回設定）

Cloud Scheduler の解放ジョブが失敗したときにメールで知らせるには、Cloud Monitoring のログベースのアラートを一度だけ設定します。デプロイ用のサービスアカウントには新しい権限は不要です。以下は手動で行います。

1. Cloud Monitoring API、Cloud Logging API、Cloud Scheduler API が有効であることを確認します。
2. メール通知チャンネルを作成します。`OWNER_EMAIL` は通知先のアドレスに置き換えてください。このコマンドは beta です。

    ```sh
    gcloud beta monitoring channels create --project=PROJECT_ID \
      --display-name="fresh-latch 運用通知" --type=email \
      --channel-labels=email_address=OWNER_EMAIL
    ```

3. 作成したチャンネルの ID を確認します。表示される `projects/PROJECT_ID/notificationChannels/CHANNEL_ID` の末尾の `CHANNEL_ID` を使います。

    ```sh
    gcloud beta monitoring channels list --project=PROJECT_ID --format='value(name)'
    ```

4. [monitoring/expired-holds-alert-policy.json](monitoring/expired-holds-alert-policy.json) は変更せず、手順3の `CHANNEL_ID` をコマンドで指定してアラートポリシーを作成します。

    ```sh
    gcloud monitoring policies create --project=PROJECT_ID \
      --policy-from-file=monitoring/expired-holds-alert-policy.json \
      --notification-channels=CHANNEL_ID
    ```

5. 次のコマンドで、ポリシーが有効になっていることを確認します。

    ```sh
    gcloud monitoring policies list --project=PROJECT_ID --format='value(displayName,enabled)'
    ```

このアラートは、Cloud Scheduler のジョブ実行がエラーで終わったときに通知します。ジョブが一時停止されている場合や削除されている場合は、ログが出ないため通知されません。Cloud Scheduler の状態は別途、確認してください。
