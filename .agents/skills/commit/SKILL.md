---
name: commit
description: Create well-formed git commits using Conventional Commits prefixes with kebab-case subjects, splitting changes into atomic commits. Use whenever the user asks to commit changes, write commit messages, split or organize commits, or clean up a working tree — even if they just say "commit this", "コミットして", or "いい感じにコミットして".
---

# Commit

Create commits that read well in history: one logical change per commit, with a Conventional Commits prefix and a kebab-case subject.

## Step 1: Understand the working tree

Run these in parallel before proposing anything:

- `git status` — what files changed
- `git diff` and `git diff --staged` — what actually changed in them
- `git log --oneline -10` — the repo's existing conventions (scope usage, language, granularity). Follow them where they don't conflict with this skill.

Read the diffs carefully. The quality of the commit plan depends on understanding what the changes actually do, not just which files they touch.

## Step 2: Plan the commit split

Aim for atomic commits: each commit is one logical change that could be reverted, cherry-picked, or reviewed on its own. This matters because reviewers and future-you bisecting a bug experience history one commit at a time — a commit that mixes a refactor with a behavior change is twice as hard to understand and impossible to revert cleanly.

Split along these seams:

- **Behavior change vs. refactor.** Renaming, extracting, or moving code is `refactor` and goes in its own commit, separate from any change in what the code does.
- **Unrelated concerns.** Two unrelated bug fixes or features are two commits, even if they were written in one sitting.
- **Keep together:** tests with the code they test, lockfiles with dependency bumps, a rename across all its call sites.
- **Generated noise** (build output, formatting-only sweeps) goes in its own commit if it must be committed at all.

If unrelated changes share one file, stage at hunk level with `git add -p` or `git apply --cached` rather than giving up on the split.

Order the commits so each one leaves the repo in a coherent state — dependencies before dependents, refactors before the behavior changes that build on them.

Don't force splitting. A single coherent change is one commit even if it touches many files.

## Step 3: Write the messages

Format:

```
<type>(<optional-scope>): <kebab-case-subject>

<optional body>
```

### Type (from Conventional Commits)

- `feat` — new or changed user-facing behavior
- `fix` — a bug fix
- `refactor` — code change that neither fixes a bug nor adds behavior
- `test` — adding or fixing tests only
- `docs` — documentation only
- `perf` — performance improvement
- `style` — formatting, whitespace, lint fixes (no logic change)
- `build` / `ci` — build system, dependencies, CI configuration
- `chore` — everything else that doesn't fit above
- `revert` — reverts a previous commit

Choosing the right type matters more than it looks: tooling (changelog generators, semver automation) parses these prefixes, and readers scan them to triage history. When in doubt between `feat` and `fix`, ask whether the change corrects unintended behavior (`fix`) or adds intended behavior (`feat`).

Breaking changes get `!` after the type (`feat!: drop-support-for-node-16`) or a `BREAKING CHANGE:` footer.

### Subject

- Kebab-case, verb-first, imperative: `add-user-auth`, `fix-null-check-on-logout`, `extract-session-parser`
- Around 50 characters or fewer; 72 is the hard limit. Long subjects get truncated in every UI that shows history.
- No trailing period. Lowercase throughout (kebab-case implies this).
- Say *what changed* in terms of intent, not mechanics — `validate-email-before-signup` rather than `add-if-statement-to-form`.

The verb-first imperative style keeps subjects parallel across history, so scanning `git log` reads like a list of what each commit does.

### Body (optional)

Write a body when the *why* isn't obvious from the diff. The diff already shows what changed; the body is the only place future readers can learn why this approach was chosen, what alternatives were rejected, or what issue it addresses. Wrap at 72 characters, concise English, plain prose or bullets — no kebab-case here.

Reference issues/PRs in the body or a footer (`Closes #123`).

## Step 4: Confirm, then execute

Present the full plan before touching anything — the user may have rules requiring confirmation for git mutations, and even without rules, the split is a judgment call they should be able to veto. Show it as a numbered list:

```
1. refactor: extract-session-parser
   src/session.ts, src/parser.ts (hunks 1-3)
2. feat: validate-email-before-signup
   src/signup.ts, src/signup.test.ts
```

After approval, execute in order:

1. Stage exactly the files (or hunks) for the first commit — never `git add -A` blindly, since it sweeps unrelated changes into the wrong commit.
2. Commit with the planned message.
3. Move to the next. If a file's hunks span two commits, stage partial hunks before each commit.

After all commits, run `git log --oneline -<n>` and `git status` to confirm the tree is clean and history looks as planned.

## Things to watch for

- **Never commit secrets**, `.env` files, or credentials — flag them to the user instead.
- Don't amend or rewrite published history unless the user explicitly asks.
- If nothing is staged and the user said "commit", the unit of work is the whole working tree — don't silently ignore untracked files that clearly belong to the change (new source files), but do exclude junk (`.DS_Store`, editor files).
