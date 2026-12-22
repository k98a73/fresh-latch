# pstack in Google Antigravity

pstack skills use Cursor names. In Antigravity, read this file once per session, then map each Cursor name in a skill with the tables below. `<pstack>` means the folder that holds `skills/` and `docs/`, which is `.agents/` in this repository. If a Cursor field has no row, drop it and say so. Use only tools that the session actually offers.

## Tools

| Cursor | Antigravity |
| --- | --- |
| `Task` | The agent's delegation or subagent tool, if the session has one. Otherwise run the steps yourself, one after another, and say so. |
| `AskQuestion` | Ask in plain text in your reply. |
| Open a todolist, or copy steps into the todolist tool | Keep the list in your reply and update it at each phase. |
| Run another pstack skill (`/name` or "the **name** skill") | Read `<pstack>/skills/<name>/SKILL.md` and follow it. |
| `Grep`, `Glob` | Use the session's search or file-listing tool. Fall back to `rg` in the shell. |

## Subagent fields

| Cursor | Antigravity |
| --- | --- |
| `subagent_type: generalPurpose` | A delegated agent with the default tools, if delegation is available. |
| `poteto-agent`, `comment-sicko` | Not available here. Those agent definitions live in `.claude/agents/` and only Claude Code reads them. Run their work inline, or delegate it with the default tools, and say so. |
| `readonly: true` | Instruct the worker "do not edit files", then check `git status` afterward. |
| `readonly: false` | A delegated agent with the default tools. |
| `environment: "cloud"` | Omit. Say that the work runs locally. |
| `environment: "local"` | Omit. |
| `run_in_background: true` | Omit. |
| `resume` | Start a new agent and paste the earlier result into its brief. |
| `file_attachments` | List the paths in the brief. |

## Models

| Cursor | Antigravity |
| --- | --- |
| Any `claude-*` slug, or `opus`, `sonnet`, `haiku`, `fable` | Omit. Run on the session model, and say so once. |
| `gemini-*` slugs | Omit. The session model is already Google's. |
| `auto` or `inherit-parent` | Omit. |
| The `pstack-models.mdc` rule, `~/.cursor/rules/pstack-models.mdc` | Not applicable. `~/.claude/rules/pstack-models.md` is read by Claude Code only. Use the session model. |

## Paths

| Cursor | Antigravity |
| --- | --- |
| `.cursor/skills/`, `~/.cursor/skills/` | `.agents/skills/` in this repository |
| `~/.cursor/plugins/`, `.cursor-plugin/plugin.json` | Not used. The plugin manifest is kept in `.agents/pstack/plugin.json` for reference only. |
| `.cursor/rules/*.mdc`, always-applied rules | `AGENTS.md` |
| `https://github.com/cursor/plugins/blob/main/pstack/<path>` | `<pstack>/<path>` when that file exists. The local copy has the skills, `docs/guide/` and `README.md`. Read the local copy and never fetch the URL. |

## Cursor-only features

Antigravity has no Cursor Automations, Bugbot, or Cursor cloud agents. When a step needs one, put one line in your reply, `Skipped in Antigravity: <step>. <reason>.`, then go on to the next step. Do not stop, ask, or retry. When a later step needs what the skipped step made, leave a placeholder and name it in the line.

| Cursor | Antigravity |
| --- | --- |
| Cursor Automations | Skip with the line. |
| Bugbot | Skip a step that starts, waits for, or configures Bugbot. Triage PR review threads with the forge command that the step gives. |
| Cursor cloud agents | Skip a step that needs the cloud agent itself. |
| A built-in PR tool | Use the forge command that the step gives, such as `gh pr create`. |
