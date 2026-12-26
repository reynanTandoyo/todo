<!-- dossier-format: 1 -->
# DEC-089 · always_in_scope in todo.toml, with DOSSIER/ as its default

- kind: decision
- status: approved
- created: 2026-12-26T08:57:26+01:00
- author: reyna
- via: reyna - claude opus 5.6
- approved: 2026-12-26T08:57:26+01:00 by reyna
- valid-from: 2026-12-26T08:57:26+01:00
- task: T-347
- topic: claims,cli
- code: src/ops/config.rs, src/ops/commit_files.rs, docs/requirements.md
- history: 2026-12-26T08:57:26+01:00 reyna via reyna - claude opus 5.6: created
- history: 2026-12-26T08:57:26+01:00 reyna via reyna - claude opus 5.6: approved

## Decision

always_in_scope in todo.toml names files every commit may change, DOSSIER/ by default; it opens only the check of done --commit, not the check that a task's own files are committed (R-SCOPE-11).

## Reason

GitHub issue 21: files that change with every task pushed agents to --force, which switches the check off for the real files too.

## Rejected

Using shared_files for it: that list means that tasks may work on a file at the same time and still have to list it. Looking on disk whether DOSSIER exists: the default does nothing in a project without the folder.
