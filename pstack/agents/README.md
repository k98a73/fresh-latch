# pstack のエージェント

Codex はこのリポジトリの `.codex/agents/` から実行定義を読み込みます。ここには上流から移植した役割と、実行定義へのリンクがあります。

| 役割 | Codex の実行定義 | モデル |
| --- | --- | --- |
| [Poteto Agent](poteto-agent.md) | [pstack-worker](../../.codex/agents/pstack-worker.toml) | Sol `xhigh` |
| [Comment Sicko](comment-sicko.md) | [pstack-comment-sicko](../../.codex/agents/pstack-comment-sicko.toml) | Sol `high` |
| Arena の設計候補 | [pstack-candidate](../../.codex/agents/pstack-candidate.toml) | Sol `high` |
| Arena の審査と独立レビュー | [pstack-reviewer](../../.codex/agents/pstack-reviewer.toml) | Sol `high` |
| 探索と独立した別案 | [pstack-explorer](../../.codex/agents/pstack-explorer.toml) | Luna `high` |

Comment Sicko は周辺コードと仕様を照合してコメントの意味を判断するため、深いコード読解を担当する Sol のレビュー系設定を使います。[上流 agents](https://github.com/cursor/plugins/tree/main/pstack/agents)
