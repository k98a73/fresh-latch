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

## 独自ドメインを APP_URL にしたあと、Scheduler が 400 で止まった記録

何をやろうとしたか: 期限切れ Hold の解放を Cloud Scheduler から HTTP で呼ぶ。呼び出し先は、デプロイ時に取得した Cloud Run の URL（`*.run.app`）にした。

### 背景

- `APP_URL` は独自ドメインを指していた
- Cloud Run の URL（`*.run.app`）は別のホストで、Scheduler はそちらを呼んでいた

### 全体の流れ

1. デプロイで Cloud Run のマイグレーションとサービス更新が成功
2. `/up` の確認（`run.app` に対して）も 200 で通過
3. Scheduler を `run.app` の URL に向けて作成・更新
4. 毎分の呼び出しが HTTP 400 で失敗し続けた（Scheduler のログ: `Original HTTP response code number = 400`）

### ハマりポイントと解決（記事の核）

#### 1. 400 の原因は、ホストが `APP_URL` と一致しないこと

症状: `run.app` のホストでは `/up` 以外の全パス（存在しないパスも含む）が 400。独自ドメインでは正常。
原因: フレームワークの `TrustHosts` は既定で `APP_URL` のホストとそのサブドメインだけを信頼し、それ以外に `400 Bad request.` を返す。`/up` は `TrustHosts` より前に処理されるため、200 になる。本番では `APP_DEBUG=false` のため、400 の詳細は画面に出ない。
解決: Scheduler の呼び出し先と、デプロイ後の `/up` 確認を `APP_URL` に変更する。

#### 2. デプロイの確認が通ってしまった

`/up` の確認は `run.app` に対して行っていたため、`TrustHosts` の 400 を検知できなかった。確認先を `APP_URL` に変えても、`APP_URL` は既定で信頼されるため、この種の不一致は `/up` だけでは見つからない。ホストを揃えることが根本の対策。

### 後片付け

- Scheduler ジョブの URI を `APP_URL` ベースに更新した。更新直後の呼び出しが HTTP 200 になり、解放の再開を確認した
- `README.md` の `APP_URL` の説明に、ホストを一致させる注意を追記

### 記事化するときの切り口候補

- 「`/up` が 200 でもデプロイは正常とは限らない」（ヘルスチェックが通る経路と、利用者の経路が違う話）
- 既定で host を検証するフレームワークで、Cloud Run の `*.run.app` と独自ドメインを併用した落とし穴

### 掲載時の注意

- 独自ドメイン、Cloud Run の URL、プロジェクト ID/番号、キーの値は記事に載せない
