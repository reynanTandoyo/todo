<!-- dossier-format: 1 -->
# DEC-090 · Long repeated output is counted, and the count names the command that shows all of it

- kind: decision
- status: approved
- created: 2026-12-26T08:57:27+01:00
- author: reyna
- via: reyna - claude opus 5.6
- approved: 2026-12-26T08:57:27+01:00 by reyna
- valid-from: 2026-12-26T08:57:27+01:00
- task: T-347
- topic: cli
- code: src/cli/check.rs, src/cli/plan.rs, src/ops/scope.rs, docs/requirements.md
- history: 2026-12-26T08:57:27+01:00 reyna via reyna - claude opus 5.6: created
- history: 2026-12-26T08:57:27+01:00 reyna via reyna - claude opus 5.6: approved

## Decision

More than 5 equal warnings of check become one line after the others, plan shows 5 unverified tasks and counts the rest, and more than 5 files in a note or refusal become a count by folder; --all and --json files_outside give everything (R-CHECK-3, R-SCOPE-10).

## Reason

GitHub issues 18 and 20. Measured on a real list: check 40 KB, 412 of 420 lines the same; plan 99 KB; 325 forced notes of up to 28 KB. Every agent pays for it with its context.

## Rejected

check --since and leaving out closed milestones: a hidden warning looks like a clean list. Shortening the notes that exist: notes are never rewritten.
