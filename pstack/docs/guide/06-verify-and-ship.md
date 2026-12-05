# 検証と提出

![実際の動作を検証する流れ](images/verification.jpg)

API の変更は [verify-fresh-latch](../../../.agents/skills/verify-fresh-latch/SKILL.md) に沿って、ローカルの PostgreSQL と HTTP エンドポイントを使って確認します。在庫追加の形式検証では [verify-stock-addition-formally](../../../.agents/skills/verify-stock-addition-formally/SKILL.md) を参照します。`$statechart` は検証出力を根拠に状態遷移を説明します。

差分の影響は `$blast-radius` で実際の呼び出し元まで確認します。PR を作る依頼では、検証済みの差分と実行結果を本文にまとめます。ブランチ作成、コミット、プッシュ、PR 操作は [AGENTS.md](../../../AGENTS.md) の承認手順に従います。

[ガイドの目次](README.md)
