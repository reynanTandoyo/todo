<!-- dossier-format: 1 -->
# DEC-087 · Naming several tasks in one done says that they share the commit; no extra option

- kind: decision
- status: approved
- created: 2026-12-26T08:57:26+01:00
- author: reyna
- via: reyna - claude opus 5.6
- approved: 2026-12-26T08:57:26+01:00 by reyna
- valid-from: 2026-12-26T08:57:26+01:00
- task: T-347
- topic: claims,cli
- code: src/cli/done.rs, src/ops/scope.rs, docs/requirements.md
- history: 2026-12-26T08:57:26+01:00 reyna via reyna - claude opus 5.6: created
- history: 2026-12-26T08:57:26+01:00 reyna via reyna - claude opus 5.6: approved

## Decision

done T-001 T-002 --commit HEAD finishes several tasks that share a commit, all or none: the files of the commit are compared with the files of all of them together, each task keeps its own files, and each note names the others (R-SCOPE-9).

## Reason

GitHub issue 19: 21 rounds of widening files in one cycle, after which files no longer said what each task touched. Naming the tasks says everything an option would say.

## Rejected

The option --shared-commit from the issue: an agent that forgets it is refused for nothing, and it adds no information. Letting done take files from the IDs in the commit subject: a typing error there would open files silently.
