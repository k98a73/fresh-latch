# デプロイ

fresh-latch は Google Cloud の Cloud Run に載せます。この文書は、初回の設定と、`main` への push で行われる自動デプロイの流れを説明します。

## CI/CD の流れ

PR と `main` への push で CI の `Rust` ジョブが実行されます。PR がないブランチで CI を動かすときは、Actions タブの **Run workflow** から手動で実行します。GitHub の `main` に対するブランチ保護で **Require status checks to pass before merging** を有効にし、GitHub Actions の `Rust` を必須にすると、fmt・Clippy・テストのいずれかが失敗した PR のマージを止められます。[GitHub のブランチ保護](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches)

`main` への push では、`Rust` ジョブと並列にコンテナをビルドして Artifact Registry に push します。両方が成功すると、そのイメージで Cloud Run Job `fresh-latch-migrate` を実行し、マイグレーションが成功した後に公開サービス `fresh-latch` を更新します。Cloud Run は起動時に `/up` を確認し、GitHub Actions もデプロイ後に `APP_URL` に対して `/up` が HTTP 200 を返すことを確認します。Cloud Scheduler の呼び出し先も `APP_URL` を使います。

`.github/workflows/ci.yml` の `changes` ジョブは、Markdown だけを変えた push では Rust のジョブ、イメージのビルド、デプロイを飛ばします。比較の基準は、`production/deployed` の状態が成功した直近の `main` のコミットです。基準が分からない場合や API が失敗した場合は、すべてのジョブを実行します。

## DB 接続の予算

Supabase は session mode で、`pool_size` 15 本を超える同時接続を `EMAXCONNSESSION`（`max clients reached in session mode`）で拒否し、アプリは 500 を返します。アプリは 1 インスタンスあたり最大 `DB_MAX_CONNECTIONS` 本（既定 10）の接続を使うため、インスタンス数に比例して接続数が増えます。

| 対象 | 設定 | 接続数 |
| --- | --- | --- |
| Cloud Run サービス `fresh-latch` | `--max=2`、`DB_MAX_CONNECTIONS=4` | 定常 2 × 4 = 8 |
| Cloud Run ジョブ `fresh-latch-migrate` | `DB_MAX_CONNECTIONS=2` | 2（実行中のみ） |
| 手元の `psql` など | 手動 | 残りの枠 |

- 定常の 2 台で 8 本です。migrate の 2 本を足しても 10 本で、`pool_size` 15 に収まります。
- `--max=2` は上限の目安で、守られるとは限りません。公式文書では、急な負荷やデプロイ中に上限を一時的に超えることがあり、超過分は通常は上限の 2 倍未満、急激なスパイクではさらに大きくなり得ると説明されています（[インスタンスの自動スケーリング](https://docs.cloud.google.com/run/docs/about-instance-autoscaling)）。そのため、3 台では 12 本、4 台では 16 本の接続が起こり得ます。
- 手元の検証では、3 台（12 本）まで接続超過は出ませんでした。4 台（16 本）では `pool_size` 15 を超えて接続が拒否され、約 0.24%（169 / 69,568 件）が 500 になりました。詳しくは [検証](verification.md) の「5. DB 接続の予算」を参照してください。
- 上限に達したときは、要求は一定時間待たされ、空きがなければ失敗します。公式の自動スケーリングの文書では、この失敗は 429 として説明されています。接続待ちは既定 30 秒で打ち切られ、その場合は 500 になります。
- `--max`（サービス全体の上限。`--help` では、トラフィックを受けるリビジョンで分け合うと説明）と `--max-instances`（リビジョンごとの上限）の違いは、`--help` と公式文書で確認しました。デプロイ中に新旧の合計がどこまで超えるかは、本番では確認していません。
- 手元の `psql` や管理用の接続も、同じ `pool_size` の枠を使います。本番の DB に接続するときは、他の接続を開かないでください。
- インスタンス数の上限、`DB_MAX_CONNECTIONS`、Supabase の `pool_size` のいずれかを変えたときは、上限に達したときの接続数（上限 × `DB_MAX_CONNECTIONS`）が `pool_size` を超えないか確かめてください。

## 初回設定

1. Google Cloud プロジェクトで Cloud Run、Artifact Registry、Secret Manager、Cloud Scheduler、IAM、Security Token Service、Service Account Credentials の API を有効にします。同じプロジェクトとリージョンに Artifact Registry の Docker リポジトリを作成します。
2. GitHub Actions 用と Cloud Run の実行用にサービスアカウントを作成します。GitHub Actions 用には対象リポジトリの Artifact Registry Writer、プロジェクトの Cloud Run Admin と Cloud Scheduler Admin、Cloud Run 実行用アカウントに対する Service Account User を付与します。さらに、デプロイ時にスケジューラー用のキーを読むため、後述の `fresh-latch-scheduler-key` に対して GitHub Actions 用アカウントの Secret Accessor を付与します。Workload Identity Federation の GitHub Provider は対象リポジトリの `repository_id`、`refs/heads/main`、`push` イベントに制限し、そのリポジトリの ID に対して GitHub Actions 用アカウントの Workload Identity User を付与します。[Google Cloud の設定手順](https://docs.cloud.google.com/iam/docs/workload-identity-federation-with-deployment-pipelines)
3. [`.env.example`](../.env.example) に記載した4つのシークレット（`fresh-latch-app-key`、`fresh-latch-database-url`、`fresh-latch-admin-api-key`、`fresh-latch-scheduler-key`）を Secret Manager に作成し、Cloud Run 実行用アカウントにそれぞれの Secret Accessor を付与します。`fresh-latch-scheduler-key` には推測されにくいランダムな値（例: `openssl rand -hex 32`）を使います。データベースは Supabase の直接接続かセッションプーラーの接続先を使い、マイグレーションに必要な権限を持つユーザーを設定します。
4. GitHub Actions の `production` 環境を作成し、デプロイ対象ブランチを `main` に設定します。[`.env.example`](../.env.example) に記載した Variables を登録します。初回デプロイ前に `APP_URL` を決める場合は、`https://fresh-latch-<project-number>.<region>.run.app` を使えます。`APP_URL` のホストは、アプリに届くホストと一致させてください。`TrustHosts` は `APP_URL` 以外のホストへのリクエストに 400 を返すため、別のホスト（例: `run.app` の URL）から呼ぶと全経路が 400 になります。[Cloud Run のサービス URL](https://docs.cloud.google.com/run/docs/triggering/https-request#deterministic-url)

## 期限切れHoldの解放失敗を通知する（初回設定）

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

4. [monitoring/expired-holds-alert-policy.json](../monitoring/expired-holds-alert-policy.json) は変更せず、手順3の `CHANNEL_ID` をコマンドで指定してアラートポリシーを作成します。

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

## 関連

- [セットアップ](setup.md)：ローカルでの起動とテスト
- [検証](verification.md)：デプロイ後に行う負荷試験の手順
