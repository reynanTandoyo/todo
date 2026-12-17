<!-- dossier-format: 1 -->
# FND-065 · phase dispatch (0.7.0) starts workers through orca worker-start, which has no op

- kind: finding
- status: approved
- created: 2026-12-17T11:32:04+01:00
- author: reyna
- via: reyna - claude opus 5.5
- approved: 2026-12-17T11:32:04+01:00 by reyna
- valid-from: 2026-12-17T11:32:04+01:00
- task: T-309
- tags: phase,dossier,worker,orca
- topic: process
- code: phase.toml
- history: 2026-12-17T11:32:04+01:00 reyna via reyna - claude opus 5.5: created
- history: 2026-12-17T11:32:04+01:00 reyna via reyna - claude opus 5.5: approved

## Observation

phase dispatch (0.7.0) starts workers through orca worker-start, which has no option to set environment variables, so a phase worker runs without DOSSIER_ROLE=worker: dossier treats it as a planner, gives it the project brief at session start and the planner rules. DEC-070 asks that workers run with DOSSIER_ROLE=worker; no repository of the owner works around this yet.
