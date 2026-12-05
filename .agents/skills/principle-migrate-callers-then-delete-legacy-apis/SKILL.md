---
name: principle-migrate-callers-then-delete-legacy-apis
description: Migrate known callers before removing a superseded interface.
---

# migrate callers then delete legacy apis

Find all callers and external compatibility obligations. Migrate owned callers, verify their observable behavior, and remove the legacy path when that removal is in scope.
