---
name: poteto-mode
description: Run pstack's evidence-driven engineering workflow. Use for Poteto mode or when the user asks to use pstack to investigate, design, implement, or verify a task.
---

# Poteto mode

1. State the goal, the observable success condition, and the smallest scope that
   can meet it. Read the repository rules, then trace the real entry point, data
   shape, and shared state. Pick a relevant workflow below.
2. For bugs, capture a failing observation before changing code when practical.
   For design, compare alternatives against the same concrete constraints. Turn
   uncertain assumptions into small, reversible experiments.
3. Work in verifiable increments. Put guards at entry points, make illegal states
   hard to represent, and examine retry and concurrent-write behavior when it
   affects the task. Keep unrelated changes out of the diff.
4. Drive the actual entry point and record commands, observed results, and gaps.
   For fresh-latch, prefer the project verification skills and the relevant gates
   in `AGENTS.md`. Review the final diff against the original goal.

## Workflows

- [Engineering](references/engineering.md) covers investigation, how, why, teach,
  architect, reframe, feature, bug fix, refactoring, TDD, prototypes, performance,
  hillclimb, and trace or runtime forensics.
- [Independent work](references/delegation.md) covers arena, swarm, interrogate,
  blast radius, eval, and the model and tool settings for parallel work.
- [Verification](references/verification.md) covers real-app and formal
  verification skill creation and maintenance, statechart, and visual parity.
- [Delivery and upkeep](references/delivery.md) covers babysit, shipping,
  autonomous runs, handoff, session review, writing, and skill upkeep.

Named workflows also have their own sibling skills. When a workflow step needs
one, read its `SKILL.md` and apply its instructions within the current task.
For examples of how to invoke a workflow, use the
[Codex pstack guide](../../../pstack/docs/guide/README.md).

Use the [compatibility table](../../../pstack/README.md#cursor-固有機能の扱い)
for Cursor-specific requests. For an unfamiliar workflow, check its purpose
there or ask for the intended outcome when that choice matters.

Use only authorized tools and respect repo approvals, including for state-changing
Git operations. A workflow invocation gives its task scope and leaves Git,
publishing, external messages, and recurring automation subject to their own
authorization. Report any workflow step skipped because a tool or prerequisite
was unavailable.
