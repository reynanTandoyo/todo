<!-- dossier-format: 1 -->
# DEC-080 · A files entry without a trailing slash and without * also covers what lies below

- kind: decision
- status: approved
- created: 2026-12-18T13:58:32+01:00
- author: reyna
- via: reyna - claude opus 5.5
- approved: 2026-12-18T13:58:32+01:00 by reyna
- valid-from: 2026-12-18T13:58:32+01:00
- topic: claims,cli
- code: src/ops/scope.rs, docs/requirements.md, docs/format.md
- history: 2026-12-18T13:58:32+01:00 reyna via reyna - claude opus 5.5: created
- history: 2026-12-18T13:58:32+01:00 reyna via reyna - claude opus 5.5: approved

## Decision

A files entry without a trailing slash and without * also covers what lies below it, in every comparison (claims, waves, next, done --commit); add, set and check warn when such an entry names an existing folder. A changed file only lies below an entry, never covers one.

## Reason

GitHub issue 14: workers wrote folder entries without the slash, and done --commit (run by phase land) refused their commits three times in one batch. A file cannot also be a folder, so anything below the entry proves it is a folder; no disk read is needed, and nothing accepted today is refused.

## Rejected

Reading the disk to decide whether an entry is a folder: the comparison would depend on the checkout and on the time it runs, and waves would get slower. Rewriting the entry to end in / on add and set: todo keeps fields as written. Changing only the done check: claims and waves would read the same entry differently from done.
