<!-- dossier-format: 1 -->
# DEC-079 · phase runs the delivery cycle on dev; dev has no upstream, so phase never pushes

- kind: decision
- status: superseded
- created: 2026-12-17T11:20:35+01:00
- author: reyna
- via: reyna - claude opus 5.5
- approved: 2026-12-17T11:20:35+01:00 by reyna
- valid-from: 2026-12-17T11:20:35+01:00
- tags: phase,push,cycle
- topic: process,testing
- revisit-if: phase gets a setting that turns off the push of phase land, or test-changed can pass cargo features
- code: phase.toml, scripts/phase-live-check.ps1, AGENTS.md
- valid-until: 2026-12-18T22:17:36+01:00
- superseded-by: DEC-083
- history: 2026-12-17T11:20:35+01:00 reyna via reyna - claude opus 5.5: created
- history: 2026-12-17T11:20:35+01:00 reyna via reyna - claude opus 5.5: approved
- history: 2026-12-18T22:17:36+01:00 reyna via reyna - claude opus 5.5: superseded — by DEC-083

## Decision

This repository runs the phase delivery cycle (phase.toml): target branch dev; test_cmd runs fmt, clippy for Windows and Linux and cargo test --all-features as a whole suite (test_scope all), because phase test-changed cannot pass --all-features; live_check_cmd is scripts/phase-live-check.ps1 on an invented list; dev tracks no upstream, so phase land never pushes and pushing stays the owner's call

## Reason

The owner asked to set phase up for this project. phase land pushes the target whenever it tracks an upstream, which would push every land to the public repository without the owner's OK and without the WSL Linux check that DEC-061 requires before a push.

## Rejected

Target main: main moves only after CI on dev is green (DEC-062). Keep dev's upstream: every land would push. phase test-changed as test_cmd: it builds tests without the test-hooks feature, so tests would be missing or fail.
