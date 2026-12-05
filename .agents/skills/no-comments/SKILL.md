---
name: no-comments
description: Review a requested diff for comments that add no rationale, contract, or constraint.
---

# no comments

Review comments in the requested scope. Preserve public contracts and rationale that the code cannot express. Remove only redundant comments or identify them if the user requested review only.

For an independent review, delegate the assigned diff to the project's
`pstack-comment-sicko` role when delegation is authorized. If named roles are
unavailable, use the [Comment Sicko brief](../../../pstack/agents/comment-sicko.md)
and GPT-6.2 Sol with high reasoning when the host supports selecting them.

See the [delivery workflow reference](../poteto-mode/references/delivery.md) for related steps and repository conventions.
