---
name: principle-migrate-callers-then-delete-legacy-apis
description: "Apply when introducing a new internal API while old callers still exist. Migrate callers and delete the old API in the same wave instead of preserving compatibility layers."
disable-model-invocation: true
---

Before you follow this skill, read the harness adapter for your agent once per session: [Claude Code](../../docs/harness/claude-code.md) or [Google Antigravity](../../docs/harness/antigravity.md). It maps the Cursor names in pstack skills to your tools.

# Migrate Callers Then Delete Legacy APIs

- Update tests to assert the new contract, and delete tests that only protect pre-refactor implementation details

**When this applies:**
- No external users depend on backward compatibility
- The project can absorb coordinated breaking changes
- The new API is part of a simplification or refactor initiative
