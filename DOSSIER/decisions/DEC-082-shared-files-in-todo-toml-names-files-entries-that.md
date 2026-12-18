<!-- dossier-format: 1 -->
# DEC-082 · shared_files in todo.toml names files entries that never make two tasks share fi

- kind: decision
- status: approved
- created: 2026-12-18T21:08:39+01:00
- author: reyna
- via: reyna - claude opus 5.5
- approved: 2026-12-18T21:08:39+01:00 by reyna
- valid-from: 2026-12-18T21:08:39+01:00
- topic: claims,cli
- code: src/ops/scope.rs, src/ops/waves.rs, src/cli/set.rs, src/ops/config.rs, docs/requirements.md
- history: 2026-12-18T21:08:39+01:00 reyna via reyna - claude opus 5.5: created
- history: 2026-12-18T21:08:39+01:00 reyna via reyna - claude opus 5.5: approved

## Decision

shared_files in todo.toml names files entries that never make two tasks share files (claim, next, list, show, summary, waves); a claim that overlaps only through them succeeds with a note. set --add-files <entries> --note <why> lets a task's agent widen its files without --force, refused with FILES_BUSY when another agent holds an added file. add, set and check warn about a files entry that is a remark such as 'bindings.ts (generated)'.

## Reason

GitHub issue 15: in one batch 6 claims were refused on registration files that every task touches, and workers waited for the orchestrator each time; a worker that had to touch one neighbouring file waited for the planner's todo set. Each worker has its own worktree and git merges the one-line changes, so the overlap on those files is not a real conflict. Widening files stays safe as long as it cannot take a file another agent holds.

## Rejected

claim --share: workers would pass it every time and it would protect nothing; the list belongs to the project. Refusing remark entries in files: todo keeps fields as written and warns, as for verify lines and folders without a slash. Dropping shared entries from files: done --commit must still see them listed.
