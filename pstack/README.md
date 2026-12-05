# pstack for Codex

![pstack のロゴ](assets/logo.png)

pstack は Lauren Tan（poteto）が、エージェントによる設計・実装・レビュー・検証を再現可能な手順にまとめた MIT ライセンスのスキル集です。中心となる Poteto mode は、依頼に合うプレイブックを選び、設計上の判断を小さな実験で確かめ、実際の動作から完了の根拠を集めます。Arena は同じ課題への独立した候補を比較し、Swarm は独立した作業を分担し、Interrogate は差分を複数の視点から調べます。[上流 README](https://github.com/cursor/plugins/blob/main/pstack/README.md) · [上流ガイド](https://github.com/cursor/plugins/tree/main/pstack/docs/guide)

この移植は上流のプレイブックと、このリポジトリに以前あった Devin 版（`ed19ec6`）を参照しています。各スキルを `.agents/skills/<スキル名>/SKILL.md` に置き、複数のスキルが使う手順は `poteto-mode/references/` に置いています。[ライセンス](LICENSE)

| 上流の構成 | このリポジトリでの配置 |
| --- | --- |
| `skills` | [Poteto mode](../.agents/skills/poteto-mode/SKILL.md) と `.agents/skills/` の個別スキル |
| `agents` | [役割の説明](agents/README.md) と `.codex/agents/` の実行定義 |
| `assets` | [ロゴ](assets/logo.png) と [ガイドの挿絵](docs/guide/images/) |
| `automations` | [Benny のプロンプトと設定例](automations/README.md) |
| `docs` | [利用ガイド全10章](docs/guide/README.md) と [Codex 対応ガイド](docs/harness/codex.md) |

## Codex で使う

このリポジトリを Codex で開き、`$` に続けてスキル名を入力します。たとえば [Poteto mode](../.agents/skills/poteto-mode/SKILL.md) は `$poteto-mode` で起動します。ChatGPT デスクトップでスキル選択が使える画面でも、各スキルを名前で選べます。[OpenAI のスキルガイド](https://learn.chatgpt.com/docs/build-skills)

```text
$poteto-mode 在庫追加の変更を調べ、現在の PostgreSQL の挙動で検証して
$arena チェックアウトの在庫確保方式を比較して
$interrogate 現在の差分を独立レビューして
$statechart 在庫追加の形式検証結果を Mermaid で説明して
```

以前の `/pstack:<スキル名>` は、Codex では `$<スキル名>` に対応します。`$poteto-help` で依頼に合うスキルを確認でき、`$setup-pstack` で設定済みのモデルを確認できます。`$principle-prove-it-works` などの設計・検証原則も個別に呼び出せます。

## モデルの対応

上流で各モデルを使う役割をもとに、実装・判断の深さ、独立した視点、探索の速さを基準として割り当てました。[上流のモデル既定値](https://github.com/cursor/plugins/blob/main/pstack/skills/setup-pstack/SKILL.md) · [Codex のサブエージェント設定](https://learn.chatgpt.com/docs/agent-configuration/subagents)

| 上流モデル | 主な役割 | Codex での設定 |
| --- | --- | --- |
| Claude Opus 5.5 Fast | 実装、バグ修正、性能改善、本レビュー | GPT-6.2 Sol。実装は `xhigh`、レビューは `high` |
| Claude Fable 5.2 | Arena と Interrogate の独立した候補 | GPT-6.2 Sol `high` を別コンテキストで実行 |
| Gemini 4 Neon | Arena と Interrogate の別視点 | GPT-6 Luna `high` で独立した探索・候補作成 |
| 旧設定の Grok | 実装とパネルの旧モデル | 実装では GPT-6.2 Sol、探索では GPT-6 Luna |

Sol は実装とレビューを担当し、Luna は高速な探索と第三の候補を担当します。Arena の採点は、候補名を伏せて独立した Sol のレビュー役に渡します。親チャットのモデルはクライアントで選び、サブエージェントの実行設定は [役割表](../.agents/skills/poteto-mode/references/delegation.md) と `.codex/agents/*.toml` にあります。[GPT-6.2 Sol](https://developers.openai.com/api/docs/models/gpt-6.2-sol) · [GPT-6 Luna](https://developers.openai.com/api/docs/models/gpt-6-luna)

## Cursor 固有機能の扱い

| Cursor / 上流の機能 | この移植での扱い |
| --- | --- |
| プラグインと Custom Modes | プロジェクトの Agent Skill を必要なチャットで呼び出す |
| Task とクラウドエージェント | Codex のサブエージェントと、独立した出力先または承認済み worktree を使う |
| `/loop` と Automation | 進行中の作業は同じチャットで完了まで追う。明示的に依頼された定期実行には ChatGPT Automations を使う |
| AskQuestion | プロジェクトの指示に従い `request_user_input` を使う |
| Bugbot、control-ui、control-cli | GitHub のチェック、実際のブラウザー、PTY、既存の API 検証スキルを使う |
| `.cursor` のチャット履歴 | 参照可能な Codex チャットやユーザーが渡した記録、引き継ぎメモを使う |
| statechart の専用レンダラー | 既存の TLC または Lean の出力を読み、確認できた遷移や依存関係を Mermaid にする |
| Benny | [ChatGPT / Codex 用の一次判定・再現プロンプト](automations/benny/README.md) を使う。Slack 新着投稿による自動起動は省略 |
| Grok Bot の webhook UI、`ketchup-video` | スキップ。チャットでの進捗要約は `ketchup` を使う |

Git 操作には、このリポジトリの [AGENTS.md](../AGENTS.md) の承認ルールが適用されます。
