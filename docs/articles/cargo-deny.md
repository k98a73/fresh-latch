# cargo-deny

cargo-deny（依存関係のライセンス、脆弱性、禁止クレート、取得元の検査）関連の作業記録。技術記事化のための素材メモ。

## deny.toml を追加した記録

依存関係のポリシーを `deny.toml` にまとめ、CI の `Rust` ジョブで `cargo deny check` を実行する。

### 背景

- 依存は crates.io の 386 件。すべて permissive なライセンスだった
- CI は既存の `Rust` ジョブに step を足す形にして、必須チェック名を変えない

### 全体の流れ

1. `cargo metadata` で依存のライセンスと取得元を一覧する
2. 実際に出たライセンスだけを `licenses.allow` に入れる
3. `cargo deny check` を実行し、出たエラーだけを直す

### ハマりポイントと解決（記事の核）

#### 1. `LLVM-exception` は許可リストに入れられない

設定の読み込みで `expected a <license> here` と出て、`deny.toml` が読めなかった。
原因: `LLVM-exception` は SPDX の例外（exception）で、ライセンス識別子ではない。
解決: `allow` から外し、`Apache-2.0 WITH LLVM-exception` を使う `winx` だけ `[[licenses.exceptions]]` で許可した。ほかの crate は `OR` の別ライセンスで通るため、例外は足さなかった。

### 後片付け

- 有効な advisory の ignore は入れていない。検出されたら理由を書いてから追加する

### 記事化するときの切り口候補

- ライセンス許可リストは「依存を見てから書く」ほうが誤って広げにくい
- SPDX の「ライセンス」と「例外」の区別で詰まった話

## CI の cargo-deny-action が設定を読めず失敗した記録

`EmbarkStudios/cargo-deny-action` の step で `cargo deny check` を実行したところ、設定の読み込みで失敗した。

### 背景

- action（v2.1.5）の Docker イメージは既定で Rust 1.85.0 を使う
- リポジトリの `.cargo/config.toml` は `include = [{ path = "...", optional = true }]` とテーブル形式で書いていた

### 全体の流れ

1. PR の CI で `Rust` ジョブの `Dependency policy` step が失敗した
2. ログでは `expected string but found table in list` が出ていた
3. action の `action.yml` と `entrypoint.sh` を確認し、`rust-version` input の仕様を見た

### ハマりポイントと解決（記事の核）

#### 1. action の既定 toolchain が古く、テーブル形式の `include` を読めない

症状: `.cargo/config.toml` の読み込みで `expected string but found table in list` と出て、step が落ちた。
原因: action は既定で Rust 1.85.0 のイメージを使う。このバージョンの cargo は `include` のテーブル形式を解釈できない。
解決: `rust-version: stable` を指定した。`entrypoint.sh` は `rust-version` が空でなければ `rustup default` でその toolchain に切り替える。CI の `dtolnay/rust-toolchain@stable` と同じ stable に合わせた。

### 記事化するときの切り口候補

- 「CI の既定ツールチェーンと、リポジトリが要求する設定形式のずれ」は、ローカルでは再現しにくい
- action の入力（`rust-version`）を読まずに既定値に頼ると、ローカルと CI で結果が変わる

### 掲載時の注意

- ログの全文は貼らず、エラーの要旨だけを書く
