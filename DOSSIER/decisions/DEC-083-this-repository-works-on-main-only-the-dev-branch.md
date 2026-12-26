<!-- dossier-format: 1 -->
# DEC-083 · This repository works on main only; the dev branch is gone. phase.toml targets m

- kind: decision
- status: superseded
- created: 2026-12-18T22:17:36+01:00
- author: reyna
- via: reyna - claude opus 5.5
- approved: 2026-12-18T22:17:36+01:00 by reyna
- valid-from: 2026-12-18T22:17:36+01:00
- topic: process,release
- supersedes: DEC-079
- code: phase.toml, AGENTS.md
- valid-until: 2026-12-27T00:44:45+01:00
- superseded-by: DEC-092
- history: 2026-12-18T22:17:36+01:00 reyna via reyna - claude opus 5.5: created
- history: 2026-12-18T22:17:36+01:00 reyna via reyna - claude opus 5.5: approved
- history: 2026-12-27T00:44:45+01:00 reyna via reyna - claude opus 5.6: superseded — by DEC-092

## Decision

This repository works on main only; the dev branch is gone. phase.toml targets main; the local main tracks no upstream, so phase land never pushes and pushing stays the owner's call, after the Windows checks and the WSL Linux check (DEC-061). Orca bases worker folders on the local main (orca repo set-base-ref --ref main). A release is the tag on main, made only after CI on main is green (DEC-062). As in DEC-079, test_cmd runs fmt, clippy for Windows and Linux and cargo test --all-features as a whole suite, and live_check_cmd is scripts/phase-live-check.ps1.

## Reason

The owner asked on 2026-12-18 to remove dev and use main only. dev only held commits until CI passed, and every push already runs the full Windows and WSL checks first; releases are marked by their tags.

## Rejected

Keeping dev as the integration branch: one more branch to move and keep in step for no protection the local checks and the tags do not give. Letting main track origin/main: phase land would push each worker's land to the public repository without the owner's OK or the WSL check.
