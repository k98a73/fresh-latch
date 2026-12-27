# デプロイ

fresh-latch は Google Cloud の Cloud Run に載せます。この文書は、初回の設定と、`main` への push で行われる自動デプロイの流れを説明します。

## CI/CD の流れ

PR と `main` への push で CI の `Rust` ジョブが実行されます。PR がないブランチで CI を動かすときは、Actions タブの **Run workflow** から手動で実行します。GitHub の `main` に対するブランチ保護で **Require status checks to pass before merging** を有効にし、GitHub Actions の `Rust` を必須にすると、fmt・Clippy・依存関係ポリシー（cargo-deny）・テストのいずれかが失敗した PR のマージを止められます。[GitHub のブランチ保護](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches)

`main` への push では、`Rust` ジョブと並列にコンテナをビルドして Artifact Registry に push します。両方が成功すると、そのイメージで Cloud Run Job `fresh-latch-migrate` を実行し、マイグレーションが成功した後に公開サービス `fresh-latch` を更新します。Cloud Run は起動時に `/up` を確認し、GitHub Actions もデプロイ後に `APP_URL` に対して `/up` が HTTP 200 を返すことを確認します。Cloud Scheduler の呼び出し先も `APP_URL` を使います。

決済成功後の確認メールは、非同期キュー（`QUEUE_CONNECTION=database`、`jobs` テーブル）に入れて送ります。キューに入ったメールを送るには、queue ワーカー（`laravel queue:work`）を常時動かす必要があります。ワーカーがなければ、メールは `jobs` テーブルに溜まったまま送られません。現時点でワーカーは Cloud Run に配備していないため、本番で確認メールを届けるには、ワーカー用の Cloud Run サービス、起動コマンド、環境変数（`DATABASE_URL` などの既存シークレット）、Cloud Run 実行用アカウントの権限を別途設定してください。

`.github/workflows/ci.yml` の `changes` ジョブは、Markdown だけを変えた push では Rust のジョブ、イメージのビルド、デプロイを飛ばします。比較の基準は、`production/deployed` の状態が成功した直近の `main` のコミットです。基準が分からない場合や API が失敗した場合は、すべてのジョブを実行します。

`.github/workflows/advisory.yml` は毎週月曜の 00:00 UTC と手動実行で、cargo-deny の `check advisories` だけを実行します。push や PR がなくても、新しく公表された脆弱性情報や yanked になったクレートを検出するためです。デプロイには関係せず、`main` にマージされるまで定期実行は動きません。

## DB 接続の予算

Supabase は session mode で、`pool_size` 15 本を超える同時接続を `EMAXCONNSESSION`（`max clients reached in session mode`）で拒否し、アプリは 500 を返します。アプリは 1 インスタンスあたり最大 `DB_MAX_CONNECTIONS` 本（既定 10）の接続を使うため、インスタンス数に比例して接続数が増えます。

| 対象 | 設定 | 接続数 |
| --- | --- | --- |
| Cloud Run サービス `fresh-latch` | `--max=2`、`DB_MAX_CONNECTIONS=3` | 定常 2 × 3 = 6 |
| Cloud Run ジョブ `fresh-latch-migrate` | `DB_MAX_CONNECTIONS=2` | 2（実行中のみ） |
| 手元の `psql` など | 手動 | 残りの枠 |

- 定常の 2 台で 6 本です。migrate の 2 本を足しても 8 本で、`pool_size` 15 に収まります。
- `--max=2` は上限の目安で、守られるとは限りません。公式文書では、急な負荷やデプロイ中に上限を一時的に超えることがあり、超過分は通常は上限の 2 倍未満、急激なスパイクではさらに大きくなり得ると説明されています。また、上限はリビジョンごとで、デプロイ中はサービス全体の台数が上限を超え得ると書かれています（[インスタンスの自動スケーリング](https://docs.cloud.google.com/run/docs/about-instance-autoscaling)）。
- 上限に達したときの接続数は、4 台で 12 本（migrate と重なると 14 本）です。`pool_size` 15 以内に収まります。6 台（18 本）以上になる急なスパイクでは、`pool_size` を超えて接続が拒否され、500 になる可能性があります。5 台（15 本）でも、migrate（2 本）や手元の `psql` などの接続が重なると 15 本を超えます。これらは起こり得るものとして扱い、防げるとは書きません。
- 手元の検証（[検証](verification.md) の「5. DB 接続の予算」）では、2 台（最大 6 本）と 4 台（最大 12 本）の両方で、接続超過の 500 は 0 件でした。4 台で `DB_MAX_CONNECTIONS=4`（16 本）を試したときは、`pool_size` 15 を超えて 169 件が 500 になりました。5 台以上は手元で試していません。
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

## 5xx の検知（初回設定）

Cloud Run サービス `fresh-latch` が 5 分間に 5xx を 1 件でも返したら、[期限切れHoldの解放失敗を通知する](#期限切れholdの解放失敗を通知する初回設定) と同じメール通知チャンネルで知らせます。DB 接続超過の 500 を含みます。[monitoring/cloud-run-5xx-alert-policy.json](../monitoring/cloud-run-5xx-alert-policy.json) はメトリクス `run.googleapis.com/request_count`（リソース `cloud_run_revision`、ラベル `response_code_class="5xx"`）を見ます。メトリクス名とラベルは[指標の一覧](https://docs.cloud.google.com/monitoring/api/metrics_gcp_p_z.md.txt)で確認しました。

1. 上の手順 3 で確認した `CHANNEL_ID` を使い、次のコマンドでポリシーを作成します。ファイルは変更しません。

    ```sh
    gcloud monitoring policies create --project=PROJECT_ID \
      --policy-from-file=monitoring/cloud-run-5xx-alert-policy.json \
      --notification-channels=CHANNEL_ID
    ```

2. 次のコマンドで、`fresh-latch 5xx 応答の検知` が `True` で表示されることを確認します。

    ```sh
    gcloud monitoring policies list --project=PROJECT_ID --format='value(displayName,enabled)'
    ```

このアラートは 5xx だけを数えます。429 や、Cloud Run 側で接続待ちが打ち切られた場合は検知しません。ログで確認する手順は後述の「本番への反映後の確認」を使ってください。

## 本番への反映後の確認

main への merge後、デプロイが終わったら次を確認します。本番の値は、この文書を書いた時点では未確認です。

1. 上限と環境変数を確認します。上限（max）が 2、`DB_MAX_CONNECTIONS` が 3 であることを見ます。Secret の値は表示されず、参照名だけが出ます。

    ```sh
    gcloud run services describe fresh-latch --project=PROJECT_ID --region=REGION --format=yaml
    ```

2. 直近のリクエストで 5xx と接続エラーがないかをログで確認します。0 件であることを見ます。接続エラーの文言は、ローカル検証で出た文言を例にしています。実際の文言とずれる場合は、直近のログで確かめてください。

    ```sh
    gcloud logging read 'resource.type="cloud_run_revision" AND resource.labels.service_name="fresh-latch" AND httpRequest.status>=500' \
      --project=PROJECT_ID --freshness=1h --limit=20
    gcloud logging read 'resource.type="cloud_run_revision" AND resource.labels.service_name="fresh-latch" AND (textPayload=~"max clients|too many connections" OR jsonPayload.message=~"max clients|too many connections")' \
      --project=PROJECT_ID --freshness=1h --limit=20
    ```

3. `/up` が 200 を返すことを確認します。GitHub Actions のデプロイ後の確認でも同じことを見ています。

本番の値は、この時点で手元から確認していません。上の 2 つのログが 0 件であることを、merge 直後に人が確認してください。

## 切り戻し

前提として、この PR の前の `main` の `.github/workflows/ci.yml` には `DB_MAX_CONNECTIONS` の指定も `--max` の指定もありません（`git show origin/main:.github/workflows/ci.yml` で確認）。そのため、PR の前のリビジョン、またはこの PR を revert して再デプロイしたリビジョンでは、`DB_MAX_CONNECTIONS` が既定の 10 になります。上限 2 × 10 = 20 本で `pool_size` 15 を超えるため、この状態を長く残さないでください。`--max` については、この `main` のワークフローに指定がないため、そのリビジョン作成時にサービスに残る値が 2 かどうかは確認できていません。

`--set-env-vars` は、指定した環境変数を含めて既存の環境変数をすべて置き換えます（`gcloud run deploy --help`）。`--update-env-vars` は指定したものだけを設定します。`--max` は省略すると、そのサービスに設定済みの値が残り得ます（省略時の動作は公式文書では確認できていません）。デプロイのたびに `--max` を明示してください。`--max` はサービス全体の上限で、リビジョンを作り直さずに変更できます（`gcloud run services update --help`）。

1. 戻し先を確認します。戻し先のリビジョンの環境変数に `DB_MAX_CONNECTIONS` があるか、その値を見ます。

    ```sh
    gcloud run revisions list --service=fresh-latch --project=PROJECT_ID --region=REGION
    gcloud run revisions describe PREVIOUS_REVISION --project=PROJECT_ID --region=REGION --format=yaml
    ```

    環境変数がないリビジョン、または `DB_MAX_CONNECTIONS` が 3 より大きいリビジョンには戻さないでください。

2. 次のどちらかで戻します。

    - 旧リビジョンへ固定します。手順 1 で値が問題ないことを確認したリビジョンだけを対象にします。

        ```sh
        gcloud run services update-traffic fresh-latch --project=PROJECT_ID --region=REGION \
          --to-revisions=PREVIOUS_REVISION=100
        ```

        公式文書には、トラフィックを特定のリビジョンへ割り当てると、「all subsequent deployments use that traffic split pattern going forward」（以後のデプロイも同じトラフィックの割り当てを使う）と書かれています（[トラフィックの移行とロールバック](https://docs.cloud.google.com/run/docs/rollouts-rollbacks-traffic-migration)）。そのため、この固定が残っている間は、次のデプロイを行っても新しいリビジョンへ自動では流れません。固定を解くには、次のコマンドで最新リビジョンへ戻します。`services update` が固定をどう扱うかは、公式の help と文書では確認できていません（未確認）。

        ```sh
        gcloud run services update-traffic fresh-latch --project=PROJECT_ID --region=REGION --to-latest
        ```

    - revert して再デプロイします。この場合、再デプロイしてから設定し直すまでの間、`DB_MAX_CONNECTIONS` が既定の 10 になっているため、再デプロイ後すぐに次を実行します。

        ```sh
        gcloud run services update fresh-latch --project=PROJECT_ID --region=REGION \
          --max=2 --update-env-vars=DB_MAX_CONNECTIONS=3
        ```

        `--update-env-vars` は指定した変数だけを変えます。台数 × 接続数は、上限 2 × 3 = 6 本（migrate を含めて 8 本）で、`pool_size` 15 以内です。

3. 切り戻しの後、次を確認します。

    ```sh
    gcloud run services describe fresh-latch --project=PROJECT_ID --region=REGION --format=yaml
    ```

    上限（max）が 2、`DB_MAX_CONNECTIONS` が 3、トラフィックが意図したリビジョンに向いていることを見ます。固定が残っている場合は、上の `--to-latest` の手順を実行してください。

`DB_MAX_CONNECTIONS=4` に戻すこともできます。その場合、2 台では 2 × 4 = 8 本（migrate を含めて 10 本）で `pool_size` 15 以内ですが、4 台まで増えると 4 × 4 = 16 本になり、`pool_size` を超えます。手元の検証で 169 件の 500 が出た条件です。

## 残るリスクと未確認のこと

- 本番の性能は未測定です。`--max=2` は定常時の処理能力の上限になります。Cloud Run は短時間の超過を許すため、実際の上限はこれより高い場合がありますが、保証はできません。
- 6 台（18 本）以上になる急なスパイクでは、`pool_size` 15 を超える接続が拒否され、500 になり得ます。5 台（15 本）でも、migrate や手元の `psql` などの接続が重なると超えます。手元の検証は 4 台までです。
- デプロイ中は、新旧リビジョンの合計がサービス全体の上限を超え得ます。本番では、新旧の合計は観測していません。
- migrate（2 本）と、稼働中のインスタンスの接続が重なったときの最大は、手元では確認していません。
- 本番の Supabase の `pool_size` が 15 であることは、Supabase のダッシュボードで確認済みです。確認の日付は記録していません。
- アラートは 5xx だけを数えます。429 や接続待ちの打ち切りは検知しません。

## 公開 API の制限と本番の既定値

- モック決済は、Cloud Run に `MOCK_PAYMENT_ENABLED` を設定しないため、本番では 403 を返します（既定の無効）。Cloud Run の環境変数は変えていません。
- レート制限は、Cloud Run に `RATE_LIMIT_ENABLED` を設定しないため有効のままです（既定の `true`）。検証用の `false` を本番に設定しないでください。
- レート制限（[API リファレンス](api.md#レート制限)）のカウントは、`CACHE_STORE` が未設定のときに既定で `database` を使います（`src/app.rs`）。未設定の既定は本来 `memory` で、インスタンスごとに数えてしまうため、この既定を変えています。Cloud Run の `--set-env-vars` は変えていません。
- クライアントの IP は、Cloud Run のフロントが付ける `X-Forwarded-For` を信頼して判定します（`trust_proxies("*")`）。Cloud Run 以外の経路を前に置くと、IP の判定が変わります。
- 上限の値は見積もりで、本番の実トラフィックでは確かめていません。上限に達したクライアントは 429 を受けます。

## 関連

- [セットアップ](setup.md)：ローカルでの起動とテスト
- [検証](verification.md)：デプロイ後に行う負荷試験の手順
