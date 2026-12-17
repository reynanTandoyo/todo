<!-- dossier-format: 1 -->
# DEC-078 · One list of verify-line warnings for check, add and set; the shell is named

- kind: decision
- status: approved
- created: 2026-12-17T10:50:18+01:00
- author: reyna
- via: reyna - claude opus 5.5
- approved: 2026-12-17T10:50:18+01:00 by reyna
- valid-from: 2026-12-17T10:50:18+01:00
- task: T-309
- tags: verify-lint,powershell,shell
- topic: verify,cli
- code: src/ops/verify_lint.rs, src/cli/set.rs, src/cli/add.rs
- history: 2026-12-17T10:50:18+01:00 reyna via reyna - claude opus 5.5: created
- history: 2026-12-17T10:50:18+01:00 reyna via reyna - claude opus 5.5: approved

## Decision

Verify-line warnings come from one list (verify_line_warnings) used by check, add and set; it adds a missing interpreter script and a backtick in a line PowerShell runs; add and set end with try it now: todo verify <ID>; the help and the planner rules name the shell (GitHub issue 13)

## Reason

A verify line written wrong failed only in the deferred wave, long after the planner wrote it; warning when it is written, with a way to try it at once, catches it while the planner still has the context. Warnings stay warnings, so nothing that works is refused.

## Rejected

Warn when the first word is not on PATH (issue 13's suggestion): T-306 dropped that on purpose, because check must not depend on what is installed on this PC. Refuse such lines: a lint can be wrong, and a refusal would block a correct line.
