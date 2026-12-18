<!-- dossier-format: 1 -->
# LES-017 · A task that changes a command's META.summary must list tests/snapshots/cli_basic

- kind: lesson
- status: approved
- created: 2026-12-17T12:13:54+01:00
- author: reyna
- via: reyna - claude opus 5.5
- confidence: experience
- task: T-309
- tags: snapshot,summary,planning
- topic: planning
- code: tests/snapshots/cli_basic__cli_overview_json.snap, src/cli
- approved: 2026-12-18T22:13:09+01:00 by reyna
- valid-from: 2026-12-18T22:13:09+01:00
- history: 2026-12-17T12:13:54+01:00 reyna via reyna - claude opus 5.5: created
- history: 2026-12-18T22:13:09+01:00 reyna via reyna - claude opus 5.5: approved

## Statement

A task that changes a command's META.summary must list tests/snapshots/cli_basic__cli_overview_json.snap in its files: the overview snapshot holds every command's summary, and a worker may not touch a file outside its list

## Valid for

Planning todo tasks that change a CLI command's summary text in this repository

## Evidence

T-312 changed the unblock summary; its worker found the stale snapshot line it could not edit, and T-317 had to be added in the middle of the cycle
