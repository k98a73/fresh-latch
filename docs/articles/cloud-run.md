# Cloud Run

Cloud Run 関連の作業記録。技術記事化のための素材メモ。

## カスタムドメインを設定した記録

Cloud Run で動かしている API に `fresh-latch.k98a73.com` というカスタムドメインを割り当てたときの記録。

### 背景

- API は Cloud Run にデプロイ済み。デフォルトでは `https://<service>-<project-number>.<region>.run.app` というURLが発行される
- ドメイン `k98a73.com` は Cloudflare で取得済み。他のアプリは `startform.k98a73.com` のように「アプリ名をサブドメインにする」運用
- 今回は `fresh-latch.k98a73.com` を Cloud Run サービス `fresh-latch` にマッピングした

### 全体の流れ

1. ドメインの所有権を Google に証明する(Search Console / DNS TXT レコード)
2. `gcloud beta run domain-mappings create` でマッピング作成
3. Cloudflare の DNS に CNAME を登録(`fresh-latch` → `ghs.googlehosted.com.`)
4. Google がマネージド証明書を自動発行するのを待つ
5. アプリ側の `APP_URL` 環境変数を新ドメインに更新

### ハマりポイントと解決(記事の核)

#### 1. `gcloud run services describe` がリージョンを対話的に聞いてくる

`--format` で値だけ取ろうとしたが、リージョン未指定だと一覧から選択させられた。
解決: 先に `gcloud run services list` でサービスのリージョンを確認するのが確実。

#### 2. `domain-mappings` は `beta` コマンド

`gcloud run domain-mappings describe` では `--region` が「unrecognized arguments」エラー。
解決: `gcloud beta run domain-mappings ...` を使う。初回実行時に beta コンポーネントのインストールを求められる(1MB未満、YでOK)。

#### 3. ドメイン未確認エラー

`domain-mappings create` が「domain does not appear to be verified」で失敗。
解決: `gcloud domains verify <ドメイン>` を実行すると Search Console の確認フローがブラウザで開く。

#### 4. 所有権確認が一度失敗した

Search Console の確認で「所有権を証明できませんでした / ドメインを検出できませんでした」と出た。
原因: Cloudflare 側への TXT レコード登録(Authorize)が完了する前に確認ボタンを押していた、または確認アカウントの不整合。
ポイント:
- Google は Cloudflare と連携して TXT レコードを自動登録してくれる(Authorize ボタンを最後まで押し切る必要がある)
- 確認は **gcloud にログインしている Google アカウントと同じアカウント** で行う必要がある
- `dig TXT <domain> +short` で `google-site-verification=...` が見えれば DNS 登録は完了している
- 親ドメイン(`k98a73.com`)を確認すればサブドメイン全体がカバーされる

#### 5. 証明書発行は待つだけ

`describe` の status が `CertificatePending` / `Unknown` でも正常。`DomainRoutable: True` と `Retry`(1分間隔で再試行)が出ていれば、あとは CNAME が正しく引ければ自動で発行される。
確認: `dig CNAME fresh-latch.k98a73.com +short` → `ghs.googlehosted.com.` が返ればOK。

#### 6. Cloudflare のプロキシ設定に注意

CNAME 登録時、Proxy status は **DNS only(グレーの雲)** にする。Proxied(オレンジ)だと Google の証明書発行チェックに失敗しうる。

### 後片付け

- GitHub Actions の `production` 環境の Variables で `APP_URL` を新ドメインに更新
- 元の `*.run.app` URL は残るので移行中も壊れない

### 記事化するときの切り口候補

- 「beta コマンドが必要だった」「アカウントの一致」など、公式手順だけだと気づきにくい落とし穴集
- Cloudflare 連携による所有権確認が意外と楽だった話
- 手順全体を「Googleへの証明 → Cloudflareへの案内」の2行で要約して初心者向けに説明する構成

### 掲載時の注意

- Google アカウントのメールアドレス、GCP プロジェクト ID/番号、検証用トークン文字列は記事に載せない
- コマンド出力を貼る場合はこれらをプレースホルダに置き換える
