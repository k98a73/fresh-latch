# Benny for Codex

Benny は障害報告の一次判定と、判定済みの不具合の再現・修正候補の作成を分担します。[上流の Benny](https://github.com/cursor/plugins/tree/main/pstack/automations/benny)

| 作業 | プロンプト | モデル |
| --- | --- | --- |
| 報告の分類、関連チケットの照合、返信案 | [Benny Triage](triage.md) | Sol `high` |
| 所有者・既存修正の確認、再現、検証 | [Benny Reproduce](reproduce.md) | Sol `xhigh` |

手動で使うには、対象の報告やトリアージ結果と一緒に該当するプロンプトを Codex に渡します。接続済みの Slack やトラッカーが使える場合は、対象を示すリンクを渡して読み取りを依頼できます。再現は対象リポジトリを開いた Codex で行います。

Cursor の新着 Slack 投稿による起動は移植対象外です。定期確認を依頼された場合は、[Benny Triage](triage.md) を Codex のプロジェクト向け Automation のプロンプトとして使い、対象チャンネルと確認間隔を指定します。個別の不具合を再現・追跡するときは現在のチャットで [Benny Reproduce](reproduce.md) を実行します。設定・接続・試運転の手順は [FOR_AGENTS.md](FOR_AGENTS.md) にあります。[ChatGPT のスケジュール機能](https://learn.chatgpt.com/docs/automations)
