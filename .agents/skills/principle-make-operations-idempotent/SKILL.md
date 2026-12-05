---
name: principle-make-operations-idempotent
description: Design a command or state transition to tolerate replay and retries.
---

# make operations idempotent

Identify the operation identity and transaction boundary. Verify that repetition and interrupted attempts converge on the intended state without duplicating effects.
