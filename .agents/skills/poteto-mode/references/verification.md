# Verification

## Maintain or create a verification skill

For fresh-latch, start with [verify-fresh-latch](../../verify-fresh-latch/SKILL.md)
and its feature map. Trace each affected implemented operation from its route
through state changes, reconcile the map, then drive each changed or audited
journey via the documented curl workflow against a disposable local database.
Exercise relevant negative paths and preserve reproducible evidence. A full
audit checks each available journey live and records inaccessible prerequisites.
Edit the verification skill and its own map or helpers for confirmed drift.
Report application regressions independently of documentation corrections.

For a new verification skill, use skill-creator. Document a safe launch and
readiness check, real entry points, deterministic setup, evidence, and cleanup.
Run the resulting workflow on a safe instance before marking it verified.
For web UI tasks use a browser, Playwright, or CDP when available. For CLI or TUI
tasks use a PTY. For visual parity, compare the same viewport, data, and state.

## Maintain or create a formal verification skill

For fresh-latch stock addition, use
[verify-stock-addition-formally](../../verify-stock-addition-formally/SKILL.md).
For a new model, pin the covered source and mapping from implementation guards,
statement boundaries, isolation, and writes to model actions. State the
invariant and bounds explicitly. Run the intended model and a deliberately
broken variant that should violate the invariant. Replay any relevant
counterexample on a disposable instance, and record its result and limitations.
Update the source revision only when model, implementation, and evidence agree.

## Statechart

For stock addition, run the project skill's checksum-pinned TLC helper and
capture its output before interpreting it. Use its `stock-view.mjs` labels for
the chart. For another TLA+ model use the project's configured TLC command,
record the config and explored-state count, and read the emitted trace in order.
When complete reachable transitions are needed, run TLC with graph output in
scratch space and derive edges from that graph. Trace severity and transitions
back to the violated rule. Report any bound, incomplete exploration, or missing
toolchain. Never infer a shortest path or a complete graph from partial output.

For Lean 4, use the project's pinned Lean toolchain. Verify the target, inspect its
dependencies with `#print axioms`, and record diagnostics and sorry-dependent
proofs. Draw observed TLA+ transitions or Lean dependencies in Mermaid and label
the displayed scope. This workflow uses tool output and Mermaid in place of
the upstream standalone renderer.
