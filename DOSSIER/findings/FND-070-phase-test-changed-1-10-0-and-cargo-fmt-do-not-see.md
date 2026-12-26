<!-- dossier-format: 1 -->
# FND-070 · phase test-changed (1.10.0) and cargo fmt do not see Rust modules that a macro d

- kind: finding
- status: approved
- created: 2026-12-27T00:39:15+01:00
- author: reyna
- via: reyna - claude opus 5.6
- approved: 2026-12-27T00:39:15+01:00 by reyna
- valid-from: 2026-12-27T00:39:15+01:00
- task: T-367
- topic: testing
- history: 2026-12-27T00:39:15+01:00 reyna via reyna - claude opus 5.6: created
- history: 2026-12-27T00:39:15+01:00 reyna via reyna - claude opus 5.6: approved

## Observation

phase test-changed (1.10.0) and cargo fmt do not see Rust modules that a macro declares: 12 unit tests of cli::report and cli::help::update were left out without a warning, and 40 command files had never been formatted. Plain pub mod lines in src/cli/mod.rs fix both. Reported as phase issue 49.

## Evidence

cargo test ran 1387 tests, phase test-changed --all 1375 with 165 units; after the change 1387 tests with 167 units (2026-12-27)
