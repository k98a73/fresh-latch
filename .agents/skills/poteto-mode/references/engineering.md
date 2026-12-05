# Engineering

## Understand the current behavior

- **Investigation / how / runtime forensics / trace forensics.** Identify the
  entry point. Follow inputs, branching, writes, and output across boundaries.
  Reproduce the symptom on a safe instance when appropriate. Correlate logs,
  traces, and code at the same revision. Identify the earliest point where
  observed behavior diverges from expectation.
- **Why / teach.** For historical intent, compare blame, diffs,
  ADRs, PRs, and tests. Separate intent supported by a source from inference. For
  teaching, walk one concrete example and explain the tradeoff at the decision
  point.
- **In-your-own-words / sharpen / bro.** Restate the goal, strengthen a prompt,
  or explain the preceding message in plain language, as requested. Preserve
  the user's intent and return the restatement or rewrite for review.

## Choose and build a shape

- **Architect / reframe / multi-phase plan.** State the boundary, data shape,
  invariants, error cases, and ownership of shared state. Compare the simplest
  viable alternatives and identify what evidence would change the decision.
  End each implementation phase with a check that demonstrates its outcome.
- **Prototype.** Build small alternatives in scratch paths. Exercise them with
  the same inputs and pick one based on observed results and maintenance cost.
- **Figure-it-out.** When the usual workflows do not fit, define the deliverable
  and evidence before choosing tools. Divide unfamiliar work at observable
  milestones and revise the approach when a check disproves an assumption.
- **Feature / bug fix / refactoring / TDD.** For a feature, test the requested
  behavior through its normal entry point. For a bug, establish the failure and
  fix the first incorrect assumption or transition. Capture a focused regression
  when existing checks would miss it. For a refactor, run the same behavior checks
  before and after. Include concurrency, retries, or legacy data when relevant.
- **Perf issue / benchmark checklist / hillclimb.** Record the baseline command,
  workload, environment, and measurement variability. Find the bottleneck and
  change one factor at a time. Repeat the same checks against each candidate.
  Keep a change only when the measurement and correctness checks justify it.
- **TypeScript best practices.** Follow the repo's TypeScript tooling and types.
  Parse external inputs at the boundary, represent mutually exclusive states with
  discriminated unions, and run the project typecheck.
