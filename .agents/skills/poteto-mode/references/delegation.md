# Independent work

Arena, Swarm, Interrogate, and Eval call for independent Codex subagents when
the selected workflow requires them and the current host allows delegation.
For other workflows, use subagents when the user or an applicable instruction
calls for it. Use the host's native subagent tools and wait for their outputs.

Read the [project agent directory](../../../../pstack/agents/README.md) for
the chosen role's actual TOML definition and any separate brief. Include those
instructions in the kickoff when the host only supports a generic subagent.

| Role | Project agent | Model | Effort |
| --- | --- | --- | --- |
| Implementation, debugging, performance and synthesis | `pstack-worker` | `gpt-6.2-sol` | `xhigh` |
| Independent review or judge | `pstack-reviewer` | `gpt-6.2-sol` | `high` |
| Comment and suppression review | `pstack-comment-sicko` | `gpt-6.2-sol` | `high` |
| Independent design candidate | `pstack-candidate` | `gpt-6.2-sol` | `high` |
| Reconnaissance or panel alternate | `pstack-explorer` | `gpt-6-luna` | `high` |

Select the project agent when the tool accepts named roles. When it exposes a
per-call model and effort instead, pass the table's values and include the role
instructions in the prompt. In tools where a model override requires a fresh
context, include the task, exact paths, scope, and success criteria in that
prompt. If a selected model is rejected, use the other listed model when
available. If the host exposes neither selection method, run the role with the
assigned session model and disclose that fallback. The parent model is selected
in the Codex or ChatGPT client.

- **Arena.** Frame one deliverable and a rubric with observable criteria. Give
  three candidates the same brief in independent contexts, using candidate,
  worker, and explorer. Give each a separate output path under scratch space.
  Have a fresh reviewer score anonymized outputs against
  the rubric. Select one base, integrate only coherent improvements, and verify
  the result yourself. This provides independent judgment within OpenAI models.
- **Swarm.** Split the work only where inputs and outputs can be owned
  independently. Give each writing worker a disjoint path or an authorized
  worktree. Integrate once in the parent chat and verify shared behavior.
- **Interrogate / blast radius.** Give independent reviewers the invariant and
  diff. For Interrogate, use the reviewer, candidate, and explorer roles with
  explicit read-only briefs. Trace affected consumers, persistence, and retry or concurrency
  boundaries. Verify findings through safe behavioral checks or a concrete code
  path. Label unsupported hypotheses and report the highest impact findings
  first. Keep security analysis defensive.
- **Eval.** Freeze task inputs, model settings, and scoring before the runs.
  Compare baseline and changed instructions in independent contexts, hiding the
  condition and treatment from the judge. Record sample size, repeatability,
  and observed tradeoffs.

When independent agents are unavailable, do the useful sequential analysis and
report which independent checks did not run. Claim blinding or independent
review only when it actually occurred.
