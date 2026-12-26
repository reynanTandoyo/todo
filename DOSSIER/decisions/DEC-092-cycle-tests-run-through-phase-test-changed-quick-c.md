<!-- dossier-format: 1 -->
# DEC-092 · Cycle tests run through phase test-changed, quick checks are stages; main only

- kind: decision
- status: approved
- created: 2026-12-27T00:44:45+01:00
- author: reyna
- via: reyna - claude opus 5.6
- approved: 2026-12-27T00:44:45+01:00 by reyna
- valid-from: 2026-12-27T00:44:45+01:00
- task: T-367
- topic: process,release
- supersedes: DEC-083
- code: phase.toml, AGENTS.md
- history: 2026-12-27T00:44:45+01:00 reyna via reyna - claude opus 5.6: created
- history: 2026-12-27T00:44:45+01:00 reyna via reyna - claude opus 5.6: approved

## Decision

The tests of a delivery cycle run through phase test-changed, and the quick checks are test stages. This repository works on main only: phase.toml targets main; the local main tracks no upstream, so phase land never pushes and pushing stays the owner's call, after the Windows checks and the WSL Linux check (DEC-061). Orca bases worker folders on the local main (orca repo set-base-ref --ref main). A release is the tag on main, made only after CI on main is green (DEC-062). In phase.toml, test_cmd is phase test-changed with rust_args --all-features; the stages fmt, clippy and clippy-linux run before it; live_check_cmd is scripts/phase-live-check.ps1. CI and the Linux check in WSL still run every test. Command modules are declared with plain mod lines, never by a macro, because phase cannot see tests in such modules.

## Reason

phase 1.10.0 refuses phase start unless phase test-changed picks the tests. The run of all tests stays in CI and WSL. On 2026-12-27 the audit missed no test, and 167 units held the same 1387 tests as cargo test. The rest of DEC-083 stays as it was.

## Rejected

Keeping cargo test --all-features as test_cmd: phase refuses it. An exception for Rust in phase.toml: not needed, all tests run this way.
