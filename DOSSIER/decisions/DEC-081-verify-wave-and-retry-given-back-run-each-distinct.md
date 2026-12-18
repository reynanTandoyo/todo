<!-- dossier-format: 1 -->
# DEC-081 · verify --wave and --retry-given-back run each distinct verify command once and c

- kind: decision
- status: approved
- created: 2026-12-18T21:08:39+01:00
- author: reyna
- via: reyna - claude opus 5.5
- approved: 2026-12-18T21:08:39+01:00 by reyna
- valid-from: 2026-12-18T21:08:39+01:00
- topic: verify,cli
- code: src/cli/verify.rs, src/ops/config.rs, docs/requirements.md, docs/json.md
- history: 2026-12-18T21:08:39+01:00 reyna via reyna - claude opus 5.5: created
- history: 2026-12-18T21:08:39+01:00 reyna via reyna - claude opus 5.5: approved

## Decision

verify --wave and --retry-given-back run each distinct verify command once and count its result for every task that has it; --jobs N or verify_jobs (default 1) runs that many at once; each run prints its tasks, result and seconds, and --json carries runs. A check is never counted as passed because a broader command passed.

## Reason

GitHub issue 16: 20 deferred checks ran one after another for about 25 minutes, many of them the same command. Every check of one run starts in the same folder, so the same command text is the same check. phase runs todo verify --wave without extra flags, so parallel runs need a todo.toml setting as well as a flag.

## Rejected

verify_covered_by or --covered-by-passed (the issue's third proposal): todo cannot judge whether one command covers another, and a wrong judgement writes a passed check that never ran; verify --mark-verified --only with a note already records such a judgement by a person. Parallel by default: commands that share a build folder only wait for each other and their output gets slower to read.
