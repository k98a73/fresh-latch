# Codex での配置と実行

| 上流の要素 | Codex で使うファイル |
| --- | --- |
| skills と playbooks | [Poteto mode](../../../.agents/skills/poteto-mode/SKILL.md) と各プロジェクトスキル |
| Task と agents | [サブエージェント定義](../../agents/README.md) |
| ブランドとガイド画像 | [ロゴ](../../assets/logo.png) と [ガイド](../guide/README.md) |
| Benny | [ローカルのプロンプトと設定例](../../automations/benny/README.md) |

- スキルは `$スキル名` で選択します。継続する作業では現在のチャットを使います。
- 個別の役割とモデルは `.codex/agents/` の TOML にあります。外部ツールと許可は親セッションから引き継ぎます。
- Cursor の Bugbot や UI 専用操作に対応する手順では、接続済みの GitHub チェック、ブラウザー、PTY、またはプロジェクトの検証スキルを使います。
- Benny の自動起動には別途設定が必要です。現在の環境で使えるトリガーとコネクターを [セットアップ手順](../../automations/benny/FOR_AGENTS.md) で確認できます。

[Codex のスキル](https://learn.chatgpt.com/docs/build-skills) · [サブエージェント](https://learn.chatgpt.com/docs/agent-configuration/subagents)
