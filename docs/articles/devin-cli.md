# Devin CLI

Devin CLI(`devin` コマンド、プラグイン)関連の作業記録。技術記事化のための素材メモ。

## CLI の導入とプラグインインストールで詰まった記録

このプロジェクトに pstack を Devin プラグインとしてインストールしようとして、CLI の導入周りで複数ハマったときの記録。

### 背景

- Devin Desktop は入っているが、ターミナルで `devin` コマンドが使えない状態だった
- `devin plugins install --local ./pstack` を実行したくて CLI を導入する必要があった

### 全体の流れ

1. `devin plugins install --local ./pstack` → `zsh: command not found: devin`
2. 公式インストーラ `curl -fsSL https://cli.devin.ai/install.sh | bash` を試みる
3. セキュリティゲート(tirith)にブロックされる
4. Devin Desktop 同梱の CLI バイナリへ symlink を作って解決
5. `devin plugins install --local ./pstack` が成功

### ハマりポイントと解決(記事の核)

#### 1. Devin Desktop を入れても `devin` コマンドは PATH に入らない

`zsh: command not found: devin`。
原因: Devin Desktop アプリ内に CLI バイナリは同梱されているが、`~/.local/bin` などへは自動でリンクされない。
解決: インストーラを実行せず、同梱バイナリへ symlink を作成するのが最短。

```text
~/.local/bin/devin
  -> /Applications/Devin.app/Contents/Resources/app/extensions/windsurf/devin/bin/devin
```

#### 2. `curl | bash` がセキュリティゲートにブロックされる

`curl -fsSL https://cli.devin.ai/install.sh | bash` が `tirith: BLOCKED [HIGH] curl_pipe_shell — Pipe to interpreter` で実行できなかった。
原因: パイプでシェルに流すコマンドをブロックするセキュリティ設定。
解決: `TIRITH=0` などで迂回せず、上記の symlink 方式に切り替えた。ブロックは素直に別手順を取るのが安全。

#### 3. プラグイン導入はリポジトリ外にもファイルを作る

`devin plugins install --local` 成功後、リポジトリ外にも以下が作られていた。

- `~/.local/bin/devin`(symlink)
- `~/.config/devin/credentials.toml`(認証情報)
- `~/.local/share/devin/cli/plugins_cache/`(プラグインキャッシュ)

ポイント: `--local` インストールはプラグインディレクトリを直接参照する形式(`devin plugins info` の source path が元ディレクトリを指す)。リポジトリを移動・削除するとプラグイン参照も壊れる。ストレージ使用量の確認は `plugins_cache` 以下を見ればよい。

### 後片付け

- `devin plugins list` / `devin plugins info pstack` でスキル数とサブエージェントを確認して完了

### 記事化するときの切り口候補

- 「`curl | bash` がブロックされたときの正しい逃げ方」(迂回ではなく同梱バイナリの利用)
- Devin Desktop と Devin CLI の関係(別物・同梱バイナリ)の図解

### 掲載時の注意

- `credentials.toml` の中身・トークン類は絶対に載せない。パスのみ記載
