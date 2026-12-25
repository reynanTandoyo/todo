<!-- dossier-format: 1 -->
# DEC-084 · A work order prints the task's newest 10 notes, except the automatic note added

- kind: decision
- status: approved
- created: 2026-12-25T09:28:08+01:00
- author: reyna
- via: reyna - claude opus 5.6
- approved: 2026-12-25T09:28:08+01:00 by reyna
- valid-from: 2026-12-25T09:28:08+01:00
- topic: agents,cli
- code: src/ops/brief.rs, src/cli/brief.rs, docs/requirements.md
- history: 2026-12-25T09:28:08+01:00 reyna via reyna - claude opus 5.6: created
- history: 2026-12-25T09:28:08+01:00 reyna via reyna - claude opus 5.6: approved

## Decision

The work order (todo brief, claim --brief, next --claim --brief) prints the task's own notes after the steps, newest last, each with its date and agent. The automatic note added is left out, at most the 10 newest are printed and never shortened, and a line says how many older ones todo show has. The JSON gets notes and notes_left_out.

## Reason

GitHub issue 17: a worker is started from the work order, so a hand-over written with todo note never reached it and the orchestrator had to copy it into the steps. The limit keeps the work order of a long-lived task readable.

## Rejected

Leaving out all notes todo writes itself: a stuck, reopened or verify failed note tells the next worker why the task came back. Cutting long notes: half a hand-over misleads. A setting for the limit: nobody needs another number.
