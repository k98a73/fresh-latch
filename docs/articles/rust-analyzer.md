# rust-analyzer

VSCode の rust-analyzer 拡張機能関連の作業記録。技術記事化のための素材メモ。

## 存在しないコードに対する古い警告が残った記録

`tests/orders.rs` の 218 行目に `clippy::useless_conversion`(useless conversion to the same type: `u64`)の警告が VSCode 上に表示され続けたときの記録。

### 背景

- Laravel for Rust 製の API。テスト追加直後に VSCode が警告を表示
- 指摘行を見ると該当コード(`u64::from()` など)は存在しない

### 全体の流れ

1. 指摘行の現在の内容を確認 → 無関係なコメント行
2. `tests/` と `src/` 全体を `u64::from` で検索 → 出現なし
3. `cargo clippy --all-targets` を実行 → 警告ゼロでクリーン
4. 結論: rust-analyzer の診断キャッシュ残り。コード側の対応は不要

### ハマりポイントと解決(記事の核)

#### 1. VSCode の警告が現在のコードと一致しない

症状: 警告内の `rust-1.100.0` 表記が、プロジェクトの toolchain と異なるバージョンの clippy を示唆。
原因: rust-analyzer が古い状態のファイルに対する診断結果をキャッシュしたまま残している。
解決: まず `cargo clippy --all-targets` で実態を確認し、CLI がクリーンなら `Cmd+Shift+P` → `rust-analyzer: Restart server`、それでも残るなら `cargo clean` 後に再チェック。「エディタの警告 = 真実」と思い込んでコードを直さない。

### 後片付け

- コード変更なし。rust-analyzer 再起動で解消見込み

### 記事化するときの切り口候補

- 「エディタの警告と cargo clippy が食い違うとき、信じるべきは CLI」という話
- rust-analyzer 内蔵 clippy と toolchain clippy のバージョン差という盲点

### 掲載時の注意

- 特になし(ログに個人情報は含まれない)
