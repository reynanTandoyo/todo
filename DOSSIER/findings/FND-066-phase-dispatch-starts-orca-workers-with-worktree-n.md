<!-- dossier-format: 1 -->
# FND-066 · phase dispatch starts Orca workers with --worktree new-child and no --base-branc

- kind: finding
- status: approved
- created: 2026-12-17T11:52:37+01:00
- author: reyna
- via: reyna - claude opus 5.5
- approved: 2026-12-17T11:52:37+01:00 by reyna
- valid-from: 2026-12-17T11:52:37+01:00
- task: T-309
- tags: phase,orca,worktree,base-branch
- topic: process
- code: phase.toml
- history: 2026-12-17T11:52:37+01:00 reyna via reyna - claude opus 5.5: created
- history: 2026-12-17T11:52:37+01:00 reyna via reyna - claude opus 5.5: approved

## Observation

phase dispatch starts Orca workers with --worktree new-child and no --base-branch, so Orca based them on origin/dev; with dev kept local (no upstream, DEC-079) the workers missed the commits not yet pushed. Fixed with orca repo set-base-ref --repo path:C:/Project/todo --ref dev; the three wave-1 worktrees were fast-forwarded to dev by hand.
