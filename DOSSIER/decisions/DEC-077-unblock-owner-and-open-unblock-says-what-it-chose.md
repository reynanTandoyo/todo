<!-- dossier-format: 1 -->
# DEC-077 · unblock --owner and --open; unblock says what it chose; session follows the owner

- kind: decision
- status: approved
- created: 2026-12-17T10:50:18+01:00
- author: reyna
- via: reyna - claude opus 5.5
- approved: 2026-12-17T10:50:18+01:00 by reyna
- valid-from: 2026-12-17T10:50:18+01:00
- task: T-309
- tags: unblock,session,stuck
- topic: claims,cli
- code: src/ops/task_ops.rs, src/cli/unblock.rs
- history: 2026-12-17T10:50:18+01:00 reyna via reyna - claude opus 5.5: created
- history: 2026-12-17T10:50:18+01:00 reyna via reyna - claude opus 5.5: approved

## Decision

unblock keeps its default (claimed when the task has an owner, else open), says on a second line which status it chose and why, and gets --owner <NAME> and --open; the session follows the owner, so an orchestrator never writes its own session onto a worker's claim (GitHub issue 12)

## Reason

A task given back by stuck or a failed check has lost its owner by design (R-STUCK-1, R-VERIFY-1), so unblock cannot guess who should get it back; the orchestrator knows and names the worker in the same command.

## Rejected

Restore the previous owner from the history automatically: a worker that gave up with stuck would get its task back without asking. --to claimed|open: claimed still needs a name, so --owner says it in one option.
