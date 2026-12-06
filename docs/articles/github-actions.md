# GitHub Actions

GitHub Actions(CI / Cloud Run デプロイ)関連の作業記録。技術記事化のための素材メモ。

## Workload Identity Federation の属性条件でデプロイが失敗した記録

`main` への push で動く Cloud Run デプロイジョブが `google-github-actions/auth@v3` ステップで失敗したときの記録。

### 背景

- CI ワークフロー(`ci.yml`)の deploy ジョブは `google-github-actions/auth@v3` + Workload Identity Federation(WIF)で GCP 認証し、`gcloud run deploy` で Cloud Run にデプロイする構成
- ジョブには `environment: production` を設定済み
- エラーは `failed to generate Google Cloud federated token ... {"error":"unauthorized_client","error_description":"The given credential is rejected by the attribute condition."}`

### 全体の流れ

1. 失敗ジョブのログを `gh run view --log` で取得し、auth ステップで落ちていることを確認
2. WIF プロバイダの属性条件(`attributeCondition`)を `gcloud iam workload-identity-pools providers describe` で確認
3. どの連言節で落ちたかはエラーから分からないため、ワークフローに `Dump OIDC claims` ステップを一時追加して実際の OIDC トークンのクレームをデコード
4. 実クレームと属性条件を突き合わせて不一致箇所を特定
5. 属性条件を修正して再デプロイ、成功を確認

### ハマりポイントと解決(記事の核)

#### 1. `sub` クレームの形式が GitHub 側で変わっていた

属性条件は `assertion.sub == 'repo:<owner>/<repo>:environment:production'` を期待していたが、実際に発行されたトークンの `sub` は `repo:<owner>@<owner_id>/<repo>@<repo_id>:environment:production` という ID 付き形式になっていた。
原因: GitHub 側の `sub` クレーム形式の変更。他の条件(`repository_id`・`repository_owner_id`・`ref`・`event_name`・`workflow_ref`)はすべて一致していた。
解決: `sub` の文字列比較は GitHub 側の仕様変更でまた壊れうるため、`sub` の比較をやめて `environment` など安定したクレームで制約する条件に更新した(`gcloud iam workload-identity-pools providers update-oidc`)。

#### 2. `environment: production` を付けると `sub` の形式が変わる

ジョブに `environment` を設定すると `sub` が `repo:...:environment:<name>` 形式になる。リポジトリ・ブランチだけを想定した条件では一致しない。
原因: GitHub OIDC の仕様(environment 使用時は sub に環境名が入る)。
解決: 属性条件は実際に発行されるクレームをダンプしてから書く。想定で書くと今回のように静かに壊れる。

#### 3. 原因特定には「実際のクレームを見る」しかない

`unauthorized_client` / `rejected by the attribute condition` はどの連言節で落ちたか教えてくれない。
解決: auth ステップの直前に一時ステップを追加し、`$ACTIONS_ID_TOKEN_REQUEST_URL&audience=...` からトークンを取得してペイロードを base64 デコードしてログ出力。原因特定後にデバッグステップは削除した。

### 後片付け

- 一時的に入れた `Dump OIDC claims` デバッグステップは原因特定後にワークフローから削除
- デプロイ成功後、Linear の受け入れ条件の未チェック項目を確認してクローズ

### 記事化するときの切り口候補

- 「`rejected by the attribute condition` はどの条件で落ちたか分からない問題」の調査手順として
- GitHub OIDC `sub` 形式の変化(`owner@id` 付き)と、`environment` 有無での形式差の解説
- 「WIF 属性条件は想定で書かずクレームをダンプして書け」という教訓

### 掲載時の注意

- GCP プロジェクト ID/番号、サービスアカウント名、WIF プール/プロバイダ名、リポジトリ ID・オーナー ID は記事に載せない
- OIDC トークンの中身・デコード出力を貼る場合はクレーム値をプレースホルダに置き換える
