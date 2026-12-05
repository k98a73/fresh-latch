---
name: principle-guard-the-context-window
description: Manage context during large reads or multi-phase work.
---

# guard the context window

Read narrow slices, capture verified facts and source pointers, and preserve work state at phase boundaries. Use subagents for bulk work when current instructions authorize delegation.
