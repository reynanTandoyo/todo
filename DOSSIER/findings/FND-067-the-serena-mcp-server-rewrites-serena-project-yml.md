<!-- dossier-format: 1 -->
# FND-067 · The Serena MCP server rewrites .serena/project.yml in every checkout when its ve

- kind: finding
- status: approved
- created: 2026-12-25T09:39:23+01:00
- author: reyna
- via: reyna - claude opus 5.6
- approved: 2026-12-25T09:39:23+01:00 by reyna
- valid-from: 2026-12-25T09:39:23+01:00
- task: T-332
- topic: process
- history: 2026-12-25T09:39:23+01:00 reyna via reyna - claude opus 5.6: created
- history: 2026-12-25T09:39:23+01:00 reyna via reyna - claude opus 5.6: approved

## Observation

The Serena MCP server rewrites .serena/project.yml in every checkout when its version adds comments or settings; phase land then refuses in each worker worktree, because the file is modified. Committing the rewritten file on the target branch fixes it for all later worktrees.

## Evidence

T-333 and T-334 on 2026-12-25: both worktrees showed the same rewrite; phase land T-334 refused with gate_refused; after commit b867874 it landed
