# pstack の取得元

- 元: https://github.com/cursor/plugins の `pstack/`(Cursor 用のルート版)
- コミット: 559923e(取得時点の `main`)
- バージョン: 0.15.51(`plugin.json`)

## 配置

| 元のパス | このリポジトリ |
| --- | --- |
| `skills/` | `.agents/skills/`(正。`.claude/skills/` の各エントリはここへのシンボリックリンク) |
| `docs/` | `.agents/docs/`(`.claude/docs` はここへのシンボリックリンク) |
| `README.md`, `LICENSE`, `plugin.json` | `.agents/pstack/`(`.claude/pstack` はここへのシンボリックリンク) |
| `agents/` | 対象外。`.claude/agents/` に Claude Code 用の定義が残っている |
| `automations/` | 対象外。Cursor Automations 用 |

Cursor の名前を読み替えるアダプタは `.agents/docs/harness/` にあり、Claude Code 用(`claude-code.md`)と Google Antigravity 用(`antigravity.md`)の2つです。

`.agents/skills/maintain-verification-skill` と `maintain-formal-verification-skill` は、このリポジトリ独自の版を残し、pstack 版では上書きしていません。

プラグインではなくプロジェクトのスキル・エージェントとして読み込まれるため、コマンドに `pstack:` は付きません(例: `/poteto-mode`)。

## 元から変えた点

- 各 `SKILL.md` の frontmatter の直後に、ハーネス別アダプタへのリンクを1段落追記(Claude Code と Antigravity の両方を指す)
- `poteto-help/SKILL.md` の README へのリンクを `../../pstack/README.md` に変更
- pre-commit フックの `git diff --cached --check` を通すため、行末の空白と末尾の空行を削除

更新するときは元のディレクトリを取り直して上の表どおりに上書きし、この3点をもう一度当てる。
