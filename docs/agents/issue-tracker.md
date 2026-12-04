# Issue tracker: Linear

Issues and specs for this repo live in the Linear project [Freshlatch](https://linear.app/k98a73/project/freshlatch-fbf4c1b6a7de/issues?layout=list&ordering=priority&grouping=workflowState&subGrouping=none&showCompletedIssues=all&showSubIssues=true&showTriageIssues=true).

Linear is the source of truth for tickets in this repo. Do not create GitHub issues or local `.scratch/` tickets unless the user explicitly asks for a temporary local draft.

## Conventions

- **Issue language**: write issue titles, descriptions, and comments in Japanese. Code identifiers and domain terms defined in `GLOSSARY.md` stay in English.
- **Create an issue**: create it in the Linear project Freshlatch. Use the Linear integration available in the agent environment (for example a Linear MCP server or Linear API credentials). If no authenticated Linear access is available, stop and tell the user what is missing instead of falling back to another tracker.
- **Read an issue**: fetch the issue's identifier, title, description, workflow state, labels, assignee, comments, parent/sub-issues, and blocking relationships.
- **List issues**: list issues in the Freshlatch project, with appropriate workflow-state and label filters.
- **Make an issue a sub-issue of a parent**: use Linear's native parent/sub-issue relationship. If native relationships are unavailable in the current integration, put `Part of <parent-issue-identifier>` at the top of the child description.
- **Blocking**: use Linear's native blocking relationship where available. If unavailable, put `Blocked by: <issue-identifier>, <issue-identifier>` near the top of the child description. A ticket is unblocked when every blocker is completed.
- **Comment on an issue**: add a Linear comment.
- **Apply / remove labels**: update the Linear issue's labels.
- **Close**: post the explanation as a Linear comment, then move the issue to a completed workflow state.

## When a skill says "publish to the issue tracker"

Create a Linear issue in the Freshlatch project.

## When a skill says "fetch the relevant ticket"

Fetch the referenced Linear issue by its identifier or URL, including its description and comments.

## Wayfinding operations

Used by `/wayfinder`. The **map** is a single Linear issue with **child** issues as tickets.

- **Map**: a single Linear issue labelled `wayfinder:map`, holding the Notes / Decisions-so-far / Fog body.
- **Child ticket**: a Linear issue linked as a sub-issue of the map, labelled `wayfinder:<type>` (`research`/`prototype`/`grilling`/`task`). Once claimed, assign the ticket to the driving dev.
- **Blocking**: use Linear's native blocking relationship where available; otherwise use a `Blocked by: ...` line near the top of the child description.
- **Frontier query**: list the map's open sub-issues with no assignee and no open blocker, in map order; the first wins.
- **Claim**: assign the Linear issue to the current user/agent as the session's first write.
- **Resolve**: comment with the answer, move the issue to a completed workflow state, then append a context pointer to the map's Decisions-so-far.
