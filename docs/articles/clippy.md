# Clippy

Clippy（Rust の lint）関連の作業記録。技術記事化のための素材メモ。

## unwrap と expect を本番コードで禁止した記録

`Cargo.toml` の `[lints.clippy]` で `unwrap_used` と `expect_used` を deny にした。

### 背景

- 本番コード（`src/`、`database/`、`build.rs`）に unwrap と expect はなかった
- テストは unwrap と expect を多用している

### 全体の流れ

1. `Cargo.toml` の `[lints]` に `unsafe_code`、`unwrap_used`、`expect_used`、`undocumented_unsafe_blocks` を書く
2. `cargo clippy --all-targets -- -D warnings` を実行し、失敗箇所を確認する
3. テストの crate ルートだけに理由コメント付きの `#![allow(clippy::unwrap_used, clippy::expect_used)]` を書く
4. 本番コードに unwrap を一時的に入れて、clippy が落ちることを確かめてから戻す

### ハマりポイントと解決（記事の核）

#### 1. `clippy.toml` の `allow-unwrap-in-tests` が効かない

テストの unwrap が `clippy.toml` で許可されず、`tests/*.rs` の 6 ファイルと `tests/support/mod.rs` が失敗した。
原因: 統合テストは `tests/` 直下ごとに別の crate になる。`allow-unwrap-in-tests` は `#[cfg(test)]` の範囲を見るため、統合テストの補助関数には効かない。
解決: 各 crate のルートと `support` モジュールに、理由コメント付きの `#![allow]` を書いた。本番コードには付けていない。

### 後片付け

- `unsafe` は現在ないため、`unsafe_code = "deny"` だけで通る。`forbid` ではなく `deny` にした。`forbid` は後から `allow` で上書きできないため、マクロが内部で出す `allow` と衝突する可能性を考えた

### 記事化するときの切り口候補

- 統合テストが別 crate になることで lint の設定が効かない話
- 本番とテストで lint の基準を分ける方法
