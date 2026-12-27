# Cloud Monitoring

Cloud Monitoring（アラートポリシー）関連の作業記録。技術記事化のための素材メモ。

## 5xx アラートのポリシーを gcloud で作成したとき、通知レート制限でつまずいた記録

何をやろうとしたか: Cloud Run サービス `fresh-latch` が 5 分間に 5xx を返したら、メール通知を送るアラートポリシーを `gcloud monitoring policies create --policy-from-file` で作る。

### 背景

- ポリシーの定義は `monitoring/cloud-run-5xx-alert-policy.json` に置き、手順書（`docs/deployment.md`）どおりに作成する想定だった
- 定義には、通知の頻度を抑える `alertStrategy.notificationRateLimit` を入れていた
- 通知チャンネルは、別のアラートで作成済みのメール通知チャンネルを使う

### 全体の流れ

1. 手順どおりに `gcloud monitoring policies create --policy-from-file=...` を実行する
2. API がリクエストを拒否し、`INVALID_ARGUMENT` で失敗する
3. 失敗した項目を探し、`notificationRateLimit` を外した一時コピーで作成する
4. 本番にポリシーが作られ、`enabled` が True であることを確認する
5. リポジトリのファイルからも `notificationRateLimit` を削除し、手順と実物を一致させる

### ハマりポイントと解決（記事の核）

#### 1. 通知レート制限は、すべてのアラートで使えるわけではない

症状: ポリシー定義を API に渡すと `INVALID_ARGUMENT` で拒否される。JSON の構文は正しく、フィールド名も公式の仕様の名前どおりだった。
原因: `notificationRateLimit` は、ログベース（log-based）のアラートでしか使えない。このポリシーは指標ベース（`run.googleapis.com/request_count` の条件）なので、対象外だった。
解決: `notificationRateLimit` の項目だけを外す。`autoClose` は指標ベースでも使えるので残す。

#### 2. 「手順どおり」の内容が、実際に通るとは限らない

症状: 手順書のとおりにコマンドを実行すれば作れるはずだったが、ファイルをそのまま使うと失敗した。
原因: 定義ファイルを書いたとき、拒否される項目が含まれていることを確かめていなかった。手順書は、ファイルが正しいことを前提にしていた。
解決: 作成前に、定義ファイルを API が受け付ける形に直す。作成後は、ポリシーの一覧と `enabled` を確認する。

### 後片付け

- 本番には、`notificationRateLimit` を除いた一時コピーでポリシーを作成した
- リポジトリの定義ファイルからも同じ項目を削除し、本番のポリシーと一致させた

### 記事化するときの切り口候補

- 「同じ名前の機能でも、アラートの種類によって使えるかどうかが違う」という落とし穴
- IaC の定義ファイルを、作成前に実際の API で通すことの大切さ（手順書は通ることを保証しない）

### 掲載時の注意

- メールアドレス、プロジェクト ID/番号、通知チャンネルの ID は記事に載せない
- コマンド出力を貼る場合は、これらをプレースホルダに置き換える
