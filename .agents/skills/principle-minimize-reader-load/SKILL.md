---
name: principle-minimize-reader-load
description: Reduce hidden state and indirection when a code path is hard to follow.
---

# minimize reader load

Trace the caller path and identify the layers or state a maintainer has to remember. Simplify the structure that contributes to the requested problem and preserve observable behavior.
