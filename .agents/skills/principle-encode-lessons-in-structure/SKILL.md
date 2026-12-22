---
name: principle-encode-lessons-in-structure
description: "Apply when you catch yourself writing the same instruction a second time, or notice a recurring correction. Encode the rule as a lint, metadata flag, runtime check, or script instead of more text."
disable-model-invocation: true
---

Before you follow this skill, read the harness adapter for your agent once per session: [Claude Code](../../docs/harness/claude-code.md) or [Google Antigravity](../../docs/harness/antigravity.md). It maps the Cursor names in pstack skills to your tools.

# Encode Lessons in Structure

If the lesson needs judgment and cannot be encoded, make the instruction more prominent and add an example of the failure mode.

**Corollary:** If the fix is structural, only use the structural fix. The instruction is the symptom.
