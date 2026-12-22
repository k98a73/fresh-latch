# Supabase

Supabase 関連の作業記録。技術記事化のための素材メモ。

## 作業ブランチ用の stack がテスト用データベースに使えなかった記録

ローカルで Rust のテストを実行しようとして、PostgreSQL へ接続できなかったときの記録。

### 背景

- fresh-latch では、ローカルの Supabase ネイティブ runtime が動かす PostgreSQL を使う
- `.env` と `.env.testing` には、main ブランチで使っている stack のポート番号を設定済みだった
- 作業ブランチ上で `supabase start --runtime native --preparation on-demand` を実行した

### 全体の流れ

1. `cargo test` が PostgreSQL への接続拒否で失敗する
2. Supabase を起動しても、テストは同じポートへ接続できない
3. Supabase が作業ブランチ用の新しい stack を作り、既存の main 用 stack とは別のポートを割り当てていたと分かる
4. main 用 stack を明示して起動し、誤って作った作業ブランチ用 stack を止める

### ハマりポイントと解決(記事の核)

#### 1. Supabase CLI がブランチごとに別の stack を選ぶ

症状: `.env.testing` のポートに PostgreSQL がなく、`cargo test` が connection refused で失敗する。`supabase start` は成功しているのに、テストからは見えない。

原因: Supabase CLI はカレントブランチに対応する stack を使う。作業ブランチでは新しい stack を作り、データベースへ別のポートを割り当てる。アプリの `.env` が指すポートは、main ブランチで使っている stack のものだった。

解決: `supabase start` の出力に表示された既存 stack を、`supabase start --stack <mainのstack> --runtime native --preparation on-demand` のように明示して起動する。誤って作った作業ブランチ用の stack は、`supabase stop --stack <作業ブランチのstack>` で止める。

### 後片付け

- 作業ブランチ用に新しく作った stack が不要なら、確認したうえで止める
- `supabase status --env` の出力にはキーが含まれるので、記事や issue には値を貼らない

### 記事化するときの切り口候補

- 「起動したのに接続できない」ときは、接続先ポートと stack の対応を疑う
- Git ブランチをまたぐ開発では、データベースをブランチごとに分けるか、同じ stack を明示するかを決めておく

### 掲載時の注意

- メールアドレス、プロジェクト ID/番号、トークン・シークレット類は記事に載せない
- stack ID やポート番号を貼る場合も、環境を特定できない値に置き換える
