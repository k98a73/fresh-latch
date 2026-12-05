# Delivery and upkeep

- **Babysit.** Follow the specific CI run, PR checks, or task through the user's
  requested completion condition in the current chat. Use the host's status
  tools or bounded polling. Investigate failures, retry authorized in-scope
  fixes, and report the final state with evidence.
- **Opening a PR / shipping / stack.** Inspect the diff, review evidence, and
  required checks at the exact head. For a stack, verify dependencies bottom up
  and stop at the first unverified item. Use the repo PR skill and authorized
  forge tooling. Verify any resulting state after the operation.
- **Autonomous run / autopilot / show-me-your-work.** Use the current Codex task
  and persist to the requested outcome within its permissions. Keep compact
  scratch notes for long work: decision, rationale, and evidence path. For
  pause or handoff, record the current revision, changed files, completed
  checks, and remaining work. For worktree cleanup, identify dirty or unmerged
  work and verify ownership before requesting any required approval.
- **Ketchup / recall / session pickup.** Read the workspace, current diff,
  handoff notes, and user-provided history. In Codex, use available chat tools
  when the user asks to inspect a specific chat. Label history gaps and avoid
  guessing from missing data.
- **Reflect / automate-me / authoring a skill / correct.** Extract a recurring
  decision from the actual task evidence. Prefer an enforceable check when it
  captures the rule. For requested skill changes, use skill-creator and validate
  against a representative task. For explicitly requested recurring work, use
  ChatGPT Automations when available. For Slack issue intake or reproduction,
  follow the relevant [Benny](../../../../pstack/automations/benny/README.md)
  prompt and setup instructions.
- **Unslop / technical writing / no-comments / no-prose.** Preserve
  meaning and verified claims, remove filler and comments that simply narrate
  the code, and retain rationale and public contracts. For agent documentation
  removal, confirm the replacement enforces the behavior before removing prose.
