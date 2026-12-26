<!-- dossier-format: 1 -->
# LES-018 · A task that changes a type must list every file that names the type in a paramet

- kind: lesson
- status: approved
- created: 2026-12-26T09:39:28+01:00
- author: reyna
- via: reyna - claude opus 5.6
- approved: 2026-12-26T09:39:28+01:00 by reyna
- valid-from: 2026-12-26T09:39:28+01:00
- confidence: experience
- task: T-347
- topic: process
- history: 2026-12-26T09:39:28+01:00 reyna via reyna - claude opus 5.6: created
- history: 2026-12-26T09:39:28+01:00 reyna via reyna - claude opus 5.6: approved

## Statement

A task that changes a type must list every file that names the type in a parameter or field, not only the files that build or read the value; search for the old type at each place the value passes through before the task is written

## Valid for

Planning todo tasks that change a Rust type which several modules pass on, with workers that may only edit listed files

## Evidence

T-358 changed Uncommitted from a String alias to a struct; plan_check in src/cli/done.rs passed it on as &[String] and was not in its files, so the worker stopped until T-361 had landed the two-line change
