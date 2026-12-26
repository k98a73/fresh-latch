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
