---
name: principle-separate-before-serializing-shared-state
description: Reduce shared mutable state before introducing coordination.
---

# separate before serializing shared state

Identify writers and ownership of each resource. Separate independent state or output paths where possible and protect the remaining shared transition at its real boundary.
