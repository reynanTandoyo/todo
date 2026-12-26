<!-- dossier-format: 1 -->
# DEC-088 · A task records all its commits; the folder is compared with the newest of them

- kind: decision
- status: approved
- created: 2026-12-26T08:57:26+01:00
- author: reyna
- via: reyna - claude opus 5.6
- approved: 2026-12-26T08:57:26+01:00 by reyna
- valid-from: 2026-12-26T08:57:26+01:00
- task: T-347
- topic: claims,cli
- code: src/cli/done.rs, src/ops/commit_files.rs, docs/requirements.md
- history: 2026-12-26T08:57:26+01:00 reyna via reyna - claude opus 5.6: created
- history: 2026-12-26T08:57:26+01:00 reyna via reyna - claude opus 5.6: approved

## Decision

A task can record several commits (--commit repeated or separated by commas) for done, set and apply. The files of all are checked together; the folder is compared with the newest of them; the refusal names a later commit that changed a file (R-SCOPE-8).

## Reason

GitHub issue 23: with one commit the task lost the commit with the real fix. The commit field was a list in the file format from the start, so nothing in the format changes.

## Rejected

Ranges such as A..HEAD: in a shared checkout a range takes in the commits of other tasks. Adding the later commit by itself: it can belong to another task.
