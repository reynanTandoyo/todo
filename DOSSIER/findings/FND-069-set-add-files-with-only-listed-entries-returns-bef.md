<!-- dossier-format: 1 -->
# FND-069 · set --add-files with only listed entries returns before anything is written, so

- kind: finding
- status: approved
- created: 2026-12-26T08:57:27+01:00
- author: reyna
- via: reyna - claude opus 5.6
- approved: 2026-12-26T08:57:27+01:00 by reyna
- valid-from: 2026-12-26T08:57:27+01:00
- task: T-348
- topic: cli
- history: 2026-12-26T08:57:27+01:00 reyna via reyna - claude opus 5.6: created
- history: 2026-12-26T08:57:27+01:00 reyna via reyna - claude opus 5.6: approved

## Observation

set --add-files with only listed entries returns before anything is written, so not only its note is lost (GitHub issue 22) but every other option of the command, such as --priority, with exit 0; and an --add-files that names no entry succeeds.

## Evidence

todo 1.11.0 in an empty repository: set T-001 --add-files a.txt --note IMPORTANT --priority P0 exits 0, TODO.md keeps P1 and has no note
