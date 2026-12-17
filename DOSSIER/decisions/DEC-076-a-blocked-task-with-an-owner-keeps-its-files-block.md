<!-- dossier-format: 1 -->
# DEC-076 · A blocked task with an owner keeps its files; block --release and the refusal free them

- kind: decision
- status: approved
- created: 2026-12-17T10:50:18+01:00
- author: reyna
- via: reyna - claude opus 5.5
- approved: 2026-12-17T10:50:18+01:00 by reyna
- valid-from: 2026-12-17T10:50:18+01:00
- task: T-309
- tags: scope,blocked,files-busy
- topic: claims,cli
- code: src/ops/scope.rs, src/cli/block.rs
- history: 2026-12-17T10:50:18+01:00 reyna via reyna - claude opus 5.5: created
- history: 2026-12-17T10:50:18+01:00 reyna via reyna - claude opus 5.5: approved

## Decision

A blocked task with an owner keeps holding its files; block --release postpones a task without holding them, and the FILES_BUSY refusal names todo release <ID> --force for a blocked holder (GitHub issue 11)

## Reason

In one shared checkout a worker that blocks its own task may have unfinished edits in its files, so freeing them by default could let another worker overwrite that work; a task postponed on purpose is given back explicitly instead, and the refusal tells the agent how.

## Rejected

Blocked tasks never hold files (issue 11's first suggestion): loses the protection of half-done edits that DEC-047 relies on. A field on the block that marks it as postponed: a new format field for what release already does.
