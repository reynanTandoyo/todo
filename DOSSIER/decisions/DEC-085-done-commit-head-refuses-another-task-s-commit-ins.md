<!-- dossier-format: 1 -->
# DEC-085 · done --commit HEAD refuses another task's commit instead of asking workers to pass a hash

- kind: decision
- status: approved
- created: 2026-12-25T10:19:00+01:00
- author: reyna
- via: reyna - claude opus 5.6
- approved: 2026-12-25T10:19:00+01:00 by reyna
- valid-from: 2026-12-25T10:19:00+01:00
- task: T-274
- topic: claims,cli
- code: src/cli/done.rs, src/ops/commit_files.rs, docs/requirements.md
- history: 2026-12-25T10:19:00+01:00 reyna via reyna - claude opus 5.6: created
- history: 2026-12-25T10:19:00+01:00 reyna via reyna - claude opus 5.6: approved

## Decision

done --commit HEAD is refused when the subject of HEAD starts with the IDs of other tasks only and one of the newest 50 commits belongs to this task; the message names that commit and the option to pass. A hash, --force, a milestone, a subject without IDs and a task without its own commit are taken as before.

## Reason

FND-062: in one shared checkout HEAD moves whenever any worker commits, and twice a worker nearly recorded a commit that was not its own. The tool can see it in the commit subject, which starts with the task ID by rule, so the work order stays ready to copy.

## Rejected

Telling workers to pass the hash that git commit printed: one more rule to remember, and the work order would hold a placeholder. A new word such as --commit own: a second way to say what HEAD says in most cases. Taking the own commit silently: HEAD would mean something else than in git.
