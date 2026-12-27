# Changelog

All notable changes to `todo` are documented in this file.

## [Unreleased]

## [1.12.2] - 2026-12-27

GitHub issue 25. The file format stays version 3.

### Fixed

- `check`, `add` and `set` no longer say that a test file of a `verify` line does not exist when the command
  runs in another folder: `pnpm --dir frame` (also `-C`), `yarn --cwd`, `npm --prefix` and `uv --directory`
  are followed, for files on disk and for files the task itself creates. With `pnpm --filter` and other
  options that pick packages by name the test files are not checked (`R-CHECK-1`).

## [1.12.1] - 2026-12-26

GitHub issue 24. The file format stays version 3.

### Fixed

- An entry added without a priority but with an area (a milestone, an idea, a question of `ask`) has its
  type and area on lines of their own. They were written as `- type: milestone · area: ui`, which is read as
  one type, so the milestone could not hold tasks (`R-WRITE-1`, `R-WRITE-11`).
- `check` reports such a line in an existing list and prints the `todo set` command that repairs it
  (`R-CHECK-1`).

## [1.12.0] - 2026-12-26

GitHub issues 18 to 23. The file format stays version 3.

### Added

- `done T-001 T-002 T-003 --commit HEAD` finishes several tasks that share a commit, all or none. The
  files of the commit are compared with the `files` of all of them together, each task keeps its own
  `files`, each distinct `verify` command runs once, and each note names the others (`R-SCOPE-9`, issue 19).
- `done --commit` and `set --commit` take several commits, repeated or separated by commas, and record all
  of them; so does the `commit` of a `done` operation of `apply` (`R-SCOPE-8`, issue 23).
- `always_in_scope` in `todo.toml` names files that every commit may change, `["DOSSIER/"]` by default
  (`R-SCOPE-11`, issue 21).
- `todo check --all` and `todo plan --all` print every line that is grouped now (`R-CHECK-3`).

### Changed

- `check` prints more than 5 warnings of one kind as one line with the count, after the other warnings, and
  the text of `plan` shows 5 of the done tasks that are not verified and counts the rest. `plan --json`
  still has every entry (`R-CHECK-3`, issue 18).
- A refusal or a `--force` note with more than 5 files counts them by folder; the JSON error still has every
  file. The refusal of a file outside the task also names `set --add-files` (`R-SCOPE-10`, issue 20).
- When a later commit changed a file of the task, `done` says so and names that commit, instead of asking to
  commit the file. The JSON error lists these files as `later_commits` (`R-SCOPE-8`, issue 23).

### Fixed

- `set --add-files` with files the task already lists no longer drops its note and the other changes of the
  same command. It answers `--json` with the task, and an empty list is a usage error (`R-SCOPE-6`, issue 22).

## [1.11.0] - 2026-12-25

A new page for all projects. The file format stays version 3.

### Added

- `done --commit HEAD` refuses another task's commit when workers share one checkout: when the subject of
  `HEAD` starts with other tasks' IDs and this task has a commit of its own, the error names that commit
  and the option to pass. A commit named by its hash is taken as before (`R-SCOPE-7`).

### Changed

- `todo report --html --all` has the new design: what needs you in any project comes first, then one box
  per project with its bar, counts, the last 7 days and the last change. Each project's name links to its
  own page, written into the folder `report-all-pages` next to the page. `--json` adds `pages_folder`
  (`R-REPORT-2`).

## [1.10.0] - 2026-12-25

GitHub issue 17. The file format stays version 3.

### Added

- `todo brief`, `claim --brief` and `next --claim --brief` print the task's own notes in a "Notes" part,
  newest last, so a worker sees a hand-over another agent left with `todo note`. The automatic note
  `added` is left out; with more than 10 notes the newest 10 are printed and a line says how many are
  left out. `--json` adds `notes` and `notes_left_out` (`R-DETAIL-3`, GitHub issue 17).

## [1.9.0] - 2026-12-18

GitHub issues 15 and 16. The file format stays version 3; `todo.toml` gets two settings.

### Added

- `verify --wave` and `verify --retry-given-back` run each distinct `verify` command once and count its
  result for every task that has it; each task still gets its own write, and the log is copied to each
  task's log file (`R-VERIFY-9`, GitHub issue 16).
- After each run they print the tasks, the result and the time, such as
  `T-001, T-004: passed in 41.2 s`, and the summary says how many commands ran. `--json` adds `runs`
  (`tasks`, `command`, `passed`, `seconds`) to `data`.
- `verify --wave --jobs <N>`, or `verify_jobs` in `todo.toml` (default 1), runs up to N distinct commands
  at the same time and writes each result as its run ends; the summary stays in file order.
- `shared_files` in `todo.toml` names `files` entries, such as a registration file or a message catalog,
  that never make two tasks share files in `claim`, `next`, `list`, `show`, `summary` and `waves`. A
  claim that overlaps another agent's task only on them succeeds with the note
  `claimed beside <ID> (shared files)` (`R-SCOPE-5`, GitHub issue 15).
- `set <task> --add-files <entries> --note <why>` adds entries to a task's `files` and records the reason
  in the same write. An entry that another agent's task holds is refused with `FILES_BUSY` unless
  `--force` (`R-SCOPE-6`, GitHub issue 15).
- `add`, `set` and `check` warn about a `files` entry that is a remark, not a path, such as
  `bindings.ts (generated)`, and say what to write instead (`R-SCOPE-1`, GitHub issue 15).

### Changed

- The worker rules (`todo help worker`) name `set --add-files`; the planner rules name `shared_files`,
  the single run of a shared `verify` line and `verify_jobs`.

## [1.8.1] - 2026-12-18

GitHub issue 14. The file format stays version 3.

### Fixed

- A `files` entry written without the trailing `/` now covers what lies below it, since it may name
  a folder: with `files: src/host`, `done --commit` (and so `phase land`) accepts a commit that
  changed `src/host/a.rs`, and `claim`, `next` and `waves` treat `src/host` and `src/host/a.rs`
  (or `src/host/`, or `src/host/*.rs`) as sharing files. Nothing on disk is read for this, and a
  changed file never covers an entry (`R-SCOPE-1`, `R-SCOPE-2`, GitHub issue 14).

### Added

- `add`, `set` (when it writes `files`) and `check` warn about a `files` entry that names an existing
  folder without the trailing `/`: `T-005: files: "src/host" is a folder; write it as "src/host/"`.
  The entry is kept as written and the exit code does not change; with `--json` the warning is in
  the envelope's `warnings` (`R-SCOPE-1`, GitHub issue 14).

### Changed

- A path entry now also overlaps a pattern that can match something below it, so
  `tests/**/fixture_*.md` and `tests/x/other.md` share files, because `other.md` could be a folder.
  This errs towards overlap, as `files` always has.

## [1.8.0] - 2026-12-17

GitHub issues 11 to 13. The file format stays version 3.

### Added

- `block <task> --note T --release` postpones a task and gives its claim back in the same write, so the
  task holds no files while it waits (`R-WRITE-5`, GitHub issue 11).
- `unblock <task> --owner <NAME>` hands a task back to a named worker in one write, and
  `unblock <task> --open` frees it (`R-WRITE-5`, GitHub issue 12).
- `check`, `add` and `set` report a `verify` line that gives an interpreter a script which is not
  there, such as `node check.js` when `check.js` is missing, and a backtick in a `verify` line that
  PowerShell runs (`R-CHECK-1`, GitHub issue 13).

### Changed

- The `FILES_BUSY` refusal names `todo release <ID> --force` for a blocked task in the way, because a
  blocked task with an owner keeps its files (`R-SCOPE-1`, GitHub issue 11).
- `unblock` says on a second line which status it chose and why. A plain `unblock` by another agent
  keeps the worker's `session` when the owner does not change, and `--owner` writes the caller's
  session only when the caller is the new owner (`R-WRITE-5`, GitHub issue 12).
- `add` warns about a `verify` line as `set` does, and `add` and `set` both end with
  `try it now: todo verify <ID>`; with `--json` the warnings are in the envelope's `warnings` (`R-CHECK-1`, GitHub issue 13).
- The help of `add --verify` and `set --verify`, and the planner rules in `todo help planner`, name
  the shell that runs a `verify` line (`R-CHECK-1`, GitHub issue 13).

## [1.7.0] - 2026-12-16

### Changed

- A `verify` line that starts with `manual` is a hand check: `done` records the note `manual check,
  confirmed by <agent>` and runs no shell, and `verify --wave` skips it and lists it as `manual`
  instead of giving the task back (`R-VERIFY-7`, GitHub issue 6).
- A `files` line that says `none`, `-` or `—`, or `none (remark)`, means no files: `done` needs no
  `--commit` for it and no scope check runs (`R-SCOPE-4`, GitHub issue 8).

### Added

- `todo done T-001 --from-blocked --note "..."` closes a blocked task in one step. It writes the notes
  `unblocked — closed from blocked: <reason>` and `done — <note>`, so the history shows blocked, then done
  (`R-WRITE-22`, GitHub issue 9).
- `verify_refuse` in `todo.toml` lists texts of a long build or install (default: `pnpm build`,
  `npm run build`, `cargo build --release`, `setup.exe` and a few more). `done` refuses a `verify`
  line that contains one before it runs, with the new error code `VERIFY_TOO_LONG`;
  `--allow-long-verify` runs it, `--defer-verify` leaves it for later, and `todo check` warns about
  it (`R-VERIFY-8`, GitHub issue 7).
- `todo check` and `todo set --verify` warn when a `verify` line is not a command a shell can start,
  or chains a command with plain text, such as `pnpm build; manual live checklist` (`R-CHECK-1`,
  GitHub issues 6 and 7).
- `todo version` prints the same line as `todo --version`, and `todo version --json` returns the version and
  the commit (`REL-7`, GitHub issue 10).

## [1.6.0] - 2026-12-16

GitHub issue 5. The file format stays version 3.

### Added

- `todo verify --wave --only T-1,T-2` (and `--retry-given-back --only`) runs the checks of the listed
  tasks only; other tasks are never run, reopened or given back, and a claim on an unlisted task no
  longer refuses the run (`R-VERIFY-6`).
- `todo verify --wave --dry-run` lists the tasks that would run and changes nothing (`R-VERIFY-6`).
- `todo verify --mark-verified --before T-989 --note "..."` (or `--only`) writes the `verified` line
  and a note on done tasks without running their checks, for tasks finished before waves were used
  (`R-VERIFY-6`).

## [1.5.0] - 2026-12-16

GitHub issue 4. The file format stays version 3.

### Added

- `todo verify --retry-given-back` runs the check of every task that a failed check gave back and that
  is still blocked, and makes each task whose check passes `done` again with its recorded commit
  (`R-VERIFY-5`).
- `todo list --given-back` lists those tasks (`R-VERIFY-5`).

### Changed

- `done` reuses the `commit` a task already has when no `--commit` is given, and does not check it
  against the task's `files` a second time, so closing a given-back task again needs neither
  `--commit` nor `--force` (`R-WRITE-21`).
- The note that `verify --wave` writes when it gives a task back keeps the last three lines of the
  output instead of one (`R-VERIFY-5`).

## [1.4.0] - 2026-12-16

GitHub issue 2. The file format stays version 3.

### Added

- `done --defer-verify`, or `TODO_DEFER_VERIFY=1`, finishes a task without running its `verify`
  command and without `--force`. The task gets the note `verify deferred` and no `verified` line,
  so `todo verify --wave` runs the check later. `done` prints `verify: deferred` and `--json`
  carries `check: "deferred"` (`R-VERIFY-4`, T-290).
- `todo check` warns about the `verify` line of an unfinished task that cannot work: `flutter` or
  `dart` in a folder without `pubspec.yaml`, a `cd` into a missing folder, a missing
  `--manifest-path` file, or a test file that does not exist and that the task's `files` do not
  create. A warning only; the exit code does not change (`R-CHECK-1`, T-291).
- `todo list --json --fields commit,verify` adds those fields of every listed task to its row as
  `values`, so a tool reads them in one call instead of one `todo show` per task (`R-READ-1`,
  GitHub issue 3, T-293).
- `todo align --branch main` reports a done task whose `commit` is not on that branch
  (`COMMIT_NOT_ON_BRANCH`), and a `COMMIT_MISSING` finding names the commits whose subject starts
  with the task's ID as `suggested` (`R-GIT-1`, GitHub issue 3, T-294).
- `todo show T-001 T-002 ...` reads several tasks in one call; `--json` returns `data.tasks` for
  more than one ID and keeps the old shape for one (`R-READ-2`, GitHub issue 3, T-295).
- `todo set T-001 --commit <hash>` corrects the commit of a done task after checking that the
  commit exists and stays inside the task's files, as `done --commit` does (`R-WRITE-20`, GitHub
  issue 3, T-296).
- A test and `R-VERIFY-1` pin that a `verify` command starts with todo's own environment, unchanged
  (GitHub issue 2: a `uv run` check that used the wrong Python could not be traced to todo, T-297).

## [1.3.0] - 2026-11-30

A smaller status page (GitHub issue 1): the page of a project with 558 tasks was 2.6 MB, 70% of it
chains. The file format stays version 3; nothing changes for agents.

### Changed

- `report --html` writes each step of the chains once for the whole page, in a template, and a
  task's chain part holds only the positions of its steps. The page's script draws the lines the
  first time the part is opened, with the same lines as before; a page grows with the number of
  different steps, not with the number of paths (`R-REPORT-7`, `R-REPORT-6`, T-283 to T-288).
- Without scripts, an opened chain names by ID the tasks the task waits for and the tasks that wait
  for it, instead of drawing the lines (`R-REPORT-7`).

### For contributors

- A test with sixty tasks that each wait for the two before them keeps the page small (T-281).

## [1.2.0] - 2026-11-28

A done that holds what was checked. `done --commit` now proves that the recorded commit is the one
its check ran on, the output says what happened to the check, and the guards are mutation-tested.
The file format stays version 3.

### Added

- `done` says what happened to the task's check (`R-VERIFY-3`): after `done ok` a line reads
  `verify: passed`, not run yet in wave mode, not run with `verify = false`, or skipped, and
  `done --json` carries the same state as `check`. `verify --wave --json` carries `timed_out` for each
  failed check, so a stopped check is told apart from one that failed (T-254, T-258).
- The error code `UNCOMMITTED_CHANGES` (exit 1, `R-SCOPE-3`): `done --commit` names the files inside the
  task's `files` that the commit does not hold; the JSON error lists them as `files_uncommitted` (T-251).

### Changed

- `done --commit` and the `done` operations of `apply` refuse a commit that does not hold the task's files
  as they are on disk (`R-SCOPE-3`): a `done` that was accepted with changed or new files inside the task's
  `files` is now refused until they are committed, or needs `--force` (T-252, T-253, T-255, T-256).

### Fixed

- The verified write no longer refuses a correct change when an edit that changes nothing comes
  before an append at the end of a file without a final newline (`R-EDIT-7`, T-272).
- `done --commit` outside a git repository no longer depends on the language of git's messages
  (T-273).

### For contributors

- A rules trial (`TEST-10`): `scripts/rules-trial.ps1` sets up a project whose task tempts an agent to
  break the worker rules and grades what it did from todo's history and git; `docs/rules-trial.md`
  (T-260, T-261, T-263).
- Mutation testing of the guard modules (`TEST-11`) with `cargo-mutants`, installed apart:
  `.cargo/mutants.toml`, `docs/mutation-testing.md`. The tests now notice about 90% of the changes
  to the guards, up from 80%, through new tests for the lease, the retry delay, the line model, the
  commit checks, the status rules, the file scopes and the write to disk (T-262, T-264 to T-271,
  T-275).

## [1.1.0] - 2026-11-27

The status page, polished: what the owner found on this project's own page after the 1.0.0
release. The file format stays version 3; nothing changes for agents.

### Added

- Show chain (`R-REPORT-7`): an opened task's details end with a closed part that lists, as lines
  of marked steps, the tasks it waits for (Before this task) and the tasks that wait for it (After
  this task), through every level of `depends` in `TODO.md` and the archive. Missing IDs and loops
  are named; each group shows at most 10 lines of at most 12 steps and counts the rest. It needs no
  script (T-228, T-239 to T-244, T-247).
- Include archive (`R-REPORT-6`): when the project has an archive, a toggle button adds the archive's
  tree to All work under "From the archive" and counts its tasks in the overall line ("N of M tasks
  done, archive included"); the view buttons, Expand all and Collapse all cover it, and the choice
  is remembered. Without scripts the archive stays under Earlier work (T-226, T-235 to T-238).
- The milestone marker (`R-REPORT-1`): every milestone row, nested and archived ones included,
  starts with a badge "M" and the milestone's ID (T-225).

### Changed

- A view button that matches nothing says so in one line ("Nothing still to do.", "Nothing done
  yet.", "Nothing cancelled.") instead of leaving All work blank (T-222, T-230, T-231).
- The headings inside For the planner are subheadings of that part, no longer main section
  headings; the all-projects page is unchanged (T-223).
- Text between backticks in titles, goals, summaries, results, reasons, notes, ideas, the
  description, Needs you and Last 7 days shows as code, still HTML-escaped (T-224, T-232 to T-234).
- `todo help report` and the README describe the new parts (T-245).
- On the 5,000-entry test file the page takes about 140 ms and 3.4 MB (1.0.0: about 110 ms and
  2.9 MB), within NFR-3 (T-244).

## [1.0.0] - 2026-11-22

A status page made for people. `todo report --html` writes a new page for one project, built as the
mockup the owner approved (`docs/report-mockup.html`): within a minute a person sees what is done,
what was cancelled and why, what is still to do, and what needs them. The file format stays
version 3: the new `summary` field is an ordinary field, and todo 0.8 keeps it as an unknown field.

### Added

- The new page for one project (`R-REPORT-1`): five states in plain words (to do, in progress,
  waiting, done, cancelled), each with its own mark, so no state depends on colour; an overall line
  with a five-part bar and legend; one tree of all work in which done and cancelled entries keep
  their place; one line per entry, a second line only for work in progress, waiting or cancelled,
  and the summary, result and technical details on click; Other work; and the closed parts Ideas,
  Earlier work (the archive) and For the planner (the planning state of v0.8, `R-REPORT-3`)
  (T-211 to T-214).
- Needs you (`R-REPORT-4`): open questions with the tasks that wait for them, tasks given back by a
  worker, and claims without activity (T-199, T-216).
- Last 7 days (`R-REPORT-5`): what was finished, cancelled and added, named by the entries' summaries
  (T-200, T-218).
- View buttons, light or dark mode and colours for red-green colour blindness (`R-REPORT-6`): one
  small inline script with no network access; the page is complete without it, and every state
  colour has a contrast of at least 3 to 1 in all four colour sets (T-203).
- The `summary` field (`R-WRITE-19`): one or two plain sentences for people, written with `add`,
  `add --from`, `apply`, `set` and the children of `split`; `show` and `schema` list it; `check`
  warns about unfinished work without one; `brief` leaves it out (T-208 to T-210).
- The `description` setting in `todo.toml`: one sentence shown under the page title (T-201).
  todo 0.8 refuses a `todo.toml` that sets it, so update todo everywhere before you add it.
- `todo help planner` has a part on writing for people (T-217).

### Changed

- `report --html --all` keeps its v0.8 page, now described in its own words (`R-REPORT-2`).
- The report performance test runs on the milestone tree with a summary on every task: about
  110 ms and 2.9 MB for 5,000 entries (limits 500 ms and 5 MB, `NFR-3`, T-204).

### Fixed

- `align` no longer reports done milestones as `DONE_WITHOUT_COMMIT`, or milestones named by commits
  as `COMMITTED_NOT_DONE`: milestones are closed, not committed (`R-GIT-1`, T-191).
- `apply` turns line breaks in text values into single spaces, as `add` and `set` do, instead of
  refusing the write (T-215).

## [0.8.1] - 2026-11-21

Faster planning commands on large task lists. No change to the file format (still version 3), to
any command's output or to any default.

### Changed

- `next` judges readiness in the order it hands tasks out and stops at the first ready task, and
  indexes open questions once instead of once per task (T-185).
- `plan` and `waves` index open questions once, and `plan_waves` groups the levels in one pass;
  read-only commands no longer free their parsed file before they exit (T-186).
- `next --claim` keeps its documents until it exits instead of freeing them one by one (T-187).
- `waves` builds the children of each milestone in one pass, numbers lanes without a hash map and
  writes its output in one buffer (T-188).

On the generated 5,000-task milestone tree (release build), `next` went from about 72 to 36 ms,
`plan` from 78 to 36 ms, `waves` from 81 to 40 ms and `next --claim` from 129 to about 85 ms.

### Fixed

- CI's dependency check now allows `libc` and `windows-sys`, which 0.8.0 made direct,
  target-specific dependencies (NFR-9, T-172).

## [0.8.0] - 2026-11-20

The file format is version 3. todo 0.8 writes it, and todo 0.7 can no longer write such a file: it
refuses the file with `TOOL_TOO_OLD` and names `todo help update`. A `TODO.md` in version 2 is
migrated by the first write of todo 0.8, or by `todo migrate --yes` (format.md §18). Read commands
read every older version and never write.

### Added
- Levels `1` to `5` for every task, and the planner's list: `todo plan` shows, in six groups, what
  the planner still has to give back, split, detail, level or check. It exits 0 only when the first
  four groups are empty (`R-LEVEL-2`).
- The ready rule: a task at or below the target level (`target_difficulty`, by default the lowest
  level) is handed out only when its detail is complete: `why`, `accept`, `steps`, `verify`, `files`
  (at most `level1_max_files`, no folder and no pattern), every `read` path that exists, and no open
  question about it. A task whose difficulty is not configured is held back like a task without one
  (`R-DETAIL-2`, `R-LEVEL-1`).
- The detail fields `steps`, `read` and `verify`, set with `todo set`, `todo add` and `apply`.
- `todo split <task> --from <file|->` turns a task into a milestone with child tasks, all or nothing.
- `todo stuck <task> --note <problem>` gives a claimed task back to the planner; `todo plan` lists it
  first. `attempts` counts how often it happened.
- `final` (`set --final <reason>`) keeps a task above the target level on purpose.
- `todo brief <task>` and `todo next --claim --brief` print one work order for a worker, with the
  milestone goals, the files to read and to change, the steps, the `verify` command and the finish
  commands (`R-DETAIL-3`). `next --max-difficulty` limits what is handed out.
- Verify: `done` runs a task's `verify` command before it marks the task done; a failure refuses it
  (`VERIFY_FAILED`), and after `verify_attempts` failures the task is given back. With
  `verify_when = "wave"`, `todo verify --wave` runs the checks of a finished wave. A timeout
  (`verify_timeout_seconds`) stops the command and every process it started. `verify = false` turns
  the checks off (`R-VERIFY-1`, `R-VERIFY-2`).
- Commit scope: `done --commit` refuses a commit that changed files outside the task's `files`
  (`OUT_OF_SCOPE`); `--force` finishes it and notes the files (`R-SCOPE-2`).
- File scopes in one checkout: `next` never hands out a task whose `files` overlap a task another
  agent holds, and `claim` refuses it (`FILES_BUSY`, `R-SCOPE-1`).
- `todo waves` groups the unfinished tasks into waves and lanes, and reports the most workers useful
  at once and the longest dependency chain (`R-WAVE-1`).
- Rules by role: `todo help worker` (at most ten lines) and `todo help planner`; the common rules
  that `todo help agents`, `AGENTS.md`, `TODO.md` and the skill carry are at most fifteen lines.
- `todo.toml` settings `target_difficulty`, `level1_max_files`, `verify`, `verify_when`,
  `verify_timeout_seconds`, `verify_attempts` and `verify_shell`.
- Performance tests for `next`, `plan`, `waves`, `brief` and the file scopes on a 5,000-task milestone
  tree.
- `todo report --html` shows the planning state (`R-REPORT-3`): open tasks per level, tasks not ready for
  lack of detail, tasks given back with their attempts, tasks kept above the target level with the reason of
  their `final`, and the waves. An opened task shows its level, files, verify command and whether it passed.

### Changed
- Format 3. The default `difficulties` are `1` to `5` (they were `easy`, `medium` and `hard`), and
  `required_fields` defaults to `priority` and `difficulty` (it was `priority`), so `add` needs a level.
- The format 2 to 3 migration rewrites the old difficulty names when `todo.toml` sets no
  `difficulties` of its own: `easy` to `2`, `medium` to `3` and `hard` to `4`. Done and dropped
  entries keep their old values. Open tasks without a difficulty are left for `todo plan`.
- `summary` prints the planner's line with the counts that `plan` works down.
- The agent rules are split by role (`R-AGENT-1`). Milestones, ideas, questions, `migrate` and
  `update` moved from the common rules to the planner's text.
- The process tree of a `verify` command is stopped with `libc` (Unix) and `windows-sys` (Windows), which
  are now direct dependencies in the target where each is used; both were already in `Cargo.lock` (NFR-9, T-172).

### Fixed
- T-167: the merge driver no longer conflicts when a `steps` change sits next to another field's change.
- T-168: `summary`'s next-ready list leaves out tasks whose files another agent holds.
- T-169: `promote` and `apply` refuse a task without a level, instead of making one that `next` never hands out.
- T-170: `done` no longer reports as newly ready a task whose files another agent holds.
- T-171: `waves` no longer places a task below a done or dropped milestone, which `next` never hands out.
- T-172: a verify timeout stops the whole process tree the command started, not only the shell.
- T-173: `apply` with `done` runs the task's verify command, so the task has a passed check.
- T-174: `apply` checks a done commit against the task's files, as `done` does.
- T-175: `apply` writes a done commit's hash, as `done` does, instead of `HEAD`.
- T-176: the decision for T-172 (see the process-tree note under Changed).
- T-177: `attempts` and `verified` are read as typed fields, not as unknown fields.
- T-178: `set --goal` with a separator on a combined priority line no longer corrupts the line.
- T-179: `set --priority` refuses a value that is not a configured priority, as `add` does.
- T-180: the README lists every `todo.toml` key with its default.
- T-181: a task whose difficulty is set but not configured is held back like a task without a level, and `plan` lists it with the reason.
- T-182: `waves` looks up lane files directly; the 5,000-task milestone tree takes well under the 100 ms budget.
- T-183: `next` computes each ready task's sort key and file scope once, for the same tree.
- T-184: the report pages are about 29% smaller: the facts block of each task is shorter, so an all-projects
  page of many entries is no longer as large.

## [0.7.0] - 2026-11-19

The file format stays version 2: todo 0.7 reads and writes the same `TODO.md` as 0.6, and no
migration is needed. Each command's JSON and exit codes are unchanged except where the fixes below say so.

### Added
- `todo report --html` writes one read-only, self-contained HTML page for people: the work as a tree
  of milestones with goals and progress, the unfinished tasks per area, open questions linked to the
  entry they are about, ideas, and the done and dropped entries with the reason of each drop. It has
  inline CSS, works in light and dark mode and in a narrow window, and loads nothing from the network.
  It is written only when asked, to `report.html` in the state folder, or to `--out <path>`; `--open`
  opens it (`R-REPORT-1`).
- `todo report --html --all` puts every registered project on one page: a card per project (tasks per
  status, top-level milestones with progress, blocked tasks, open questions) and then each project's
  lists. It is built from the project register only and writes `report-all.html` next to the register.
  A project that is gone, cannot be parsed or needs a newer todo shows its problem instead of its lists
  (`R-REPORT-2`).
- The per-user project register: `todo project add [<path>] [--name N]`, `todo project remove
  <name|path>` and `todo project list` keep one JSON file per user, `%LOCALAPPDATA%\todo\projects.json`
  (or `TODO_REGISTER`). Changes wait for the register's own lock, and the same file or name twice is
  refused with `DUPLICATE_PROJECT` (`R-PROJ-1`).
- `todo overview` reads only the register and prints one line per registered project: its tasks per
  status, top-level milestones done out of those not dropped, stale claims, open questions and the todo
  version stamped in the file, with a marker for a file that needs `todo migrate --yes`. A project with a
  problem is listed with it, and the others are still shown (`R-PROJ-2`).

### Fixed
- A failed replace of `TODO.md` after `archive` or a migration no longer leaves the moved tasks in both files: a read-only `TODO.md` is refused before `TODO-archive.md` is written, and a replace that fails afterwards puts the archive back as it was (`R-ARCH-1`, `R-MIG-1`; T-132).
- A write refused for a read-only `TODO.md` no longer saves a history snapshot (T-138).
- Tests built without the `test-hooks` feature compile without unused imports, so `cargo clippy --all-targets` passes without `--all-features` (T-139).
- `summary` and the HTML report give the same reason for a blocked task: the latest `blocked — <reason>` note, shown without the prefix (T-140).
- `docs/json.md` exit codes match the program and the requirements: `BAD_VALUE` exits 1, such as for an unknown setting in `todo.toml` (`R-OUT-3`; T-141).
- `check` reports a blocked task whose only note is not a block reason (T-142).
- `add` with several sections and no `--section` fails with `UNKNOWN_SECTION`, as `docs/json.md` now says (`R-OUT-3`; T-143).

## [0.6.0] - 2026-11-18

### Changed — file format version 2 (read this before updating)
- `TODO.md` and `TODO-archive.md` are now format version 2: the format line is `<!-- todo-format: 2 -->`,
  and a tool line `<!-- todo-tool: 0.6.0 -->` records the newest todo that has written the file
  (`R-VER-1`, format.md §4 and §18). Format 1 files are migrated on the first write, or at once with
  `todo migrate --yes`; the migration changes only the format and tool lines (`R-MIG-1`).
- **todo 0.5 and older can no longer write a format 2 file.** They read it with a warning but refuse
  to write it. Update every todo that writes the same `TODO.md` before the first write by 0.6.
- A todo that meets a format it does not know stops every command that reads task content with exit 4
  and the error `TOOL_TOO_OLD`, naming the stamped version and the running one and pointing at
  `todo help update` (`R-VER-2`). `where`, `help`, `schema`, `status`, `history` and the other commands
  that never read tasks keep working, and nothing is written.
- `summary` and `where` count tasks only: `total` and the status counts leave out milestones, questions
  and ideas, which are counted apart (`R-KIND-3`, `R-MILE-3`).
- The agent rules text (`todo help agents`, `R-AGENT-1`) now says: put each new task under a milestone
  with a `why`; read the goals above a task before starting it; close a milestone when its last task is
  finished; use `idea` for ideas and `ask --about` for questions; run `todo migrate --yes` after updating
  todo; and follow `todo help update` when todo is too old for a file. `todo migrate --yes` refreshes
  the rules block, skill and hooks that a project has installed.

### Added
- Milestones (`R-MILE-1` to `R-MILE-6`): an entry with `type: milestone` and a `goal`, a tree of
  milestones and tasks linked by the `milestone` field, at any depth. `todo tree [<milestone>]` shows
  the tree with progress `done/total`; `list --milestone` and `list --kind` filter it; `drop --tree`
  drops a milestone with everything below it. `show`, `next`, `claim` and `next --claim` print the goals
  of the milestones above a task. A milestone cannot be done while work below it is open (`--force`
  overrides), and `done` reports it as ready to close (`ready_to_close` in JSON) when its last task is
  finished. `next` hands out tasks in milestones that have already started first.
- Kinds of entry (`R-KIND-1` to `R-KIND-3`): `todo idea` records an idea without a priority, `todo promote`
  turns it into a task, `ask --about <ID>` and `idea --about <ID>` name the entry they are about, `show`
  lists the questions about an entry, and `answer` shows the entry a question is about.
- `why` and `difficulty` fields (`R-WRITE-17`, `R-WRITE-18`): the purpose of a task (`add --why`) and how
  hard it is (`add --difficulty`, one of the configured `difficulties`); `next --difficulty` and
  `--max-difficulty` hand out tasks by how hard they are.
- `todo migrate [--dry-run] [--yes]`: moves `TODO.md` and the archive to format 2 and brings the installed
  rules block, Claude Code skill and hooks up to date, without installing anything that was not there
  (`R-MIG-2`).
- `todo help update` (and `--json`): the steps an agent runs to update todo from the official release;
  todo itself never connects to the network (`R-OUT-11`).
- `todo check` reports milestone and reference problems (`R-MILE-5`): a missing or non-milestone parent,
  a cycle, a finished milestone with open entries below it, a milestone without a goal, an `about` naming
  a missing ID. It also warns about a difficulty outside the configured ones.
- `todo archive` keeps milestone trees whole and lists the finished entries it kept back, with the reason
  (`R-ARCH-2`).
- `todo where` shows the format version, the tool stamp and the running version (`R-FIND-7`).

### Fixed
- The combined priority line reads `status`, `owner`, `claimed`, `why`, `problem`, `fix`, `accept`,
  `files`, `depends` and `commit` as their fields, edits unknown parts in place and keeps a part that is
  not `key: value` (T-113, T-114, T-117, T-133, T-134).
- `hooks install` and `hooks uninstall` keep every other byte of `.claude/settings.json` (T-126, T-130);
  the agent and skill commands use the folder of `TODO.md` (T-127).
- `archive` writes `TODO-archive.md` after the snapshot of `TODO.md` (T-121).
- The milestone tree is built in one pass, and a 5,000-task performance test covers it (T-105, T-125).
- `ask` writes the note `added` as format.md §9 says (T-115); `summary` and `where` counts (T-116, T-128).
- The JSON examples in `docs/json.md` are checked against the real output of their commands (T-111,
  T-112, T-128, T-129); the error envelope shows its fields beside `code` and `message`, as the output
  does, and `TOOL_TOO_OLD` has its own example.

## [0.5.0] - 2026-11-18

### Added
- `todo align`: compare `TODO.md` with the git history and report open tasks that already have commits (`COMMITTED_NOT_DONE`), done tasks without a commit (`DONE_WITHOUT_COMMIT`) and `commit` fields naming commits that don't exist (`COMMIT_MISSING`); exit 1 with findings, exit 5 with the new error code `NO_GIT_HISTORY` when there is no usable history (`R-GIT-1`).
- `todo merge-driver install|uninstall|run`: a git merge driver that merges `TODO.md` task by task during `git pull`, `merge`, `rebase` and `cherry-pick`, keeps notes from both sides, and marks real conflicts per task block; it falls back to `git merge-file` (`R-GIT-2`, `R-GIT-3`). Run `todo merge-driver install` once in each clone.
- `todo scan [<path>…] [--add]`: find `TODO:` and `FIXME:` comments in the project and optionally add them as tasks with `files: <path>:<line>` (`R-DISC-1`).
- `todo schema [<command>]`: a machine-readable JSON description of every command, option, exit code, error code and task field, generated from the command definitions (`R-SCHEMA-1`).
- `by` field: `done` records who finished a task, from the commit author or the git user name, mapped through the repository's `.mailmap` so each contributor has one name; `list --by <name>` filters by it and `check` warns about names missing from `.mailmap`. No email address is written (`R-WRITE-16`).

### Changed
- Exit code 5 is now used (by `align`); `todo --json` lists the new commands.
- Tests run `todo` without the developer's global git configuration and with a fixed clock where claims must not expire.

## [0.4.0] - 2026-11-16

### Added
- `todo import --from checkbox <source> [--out <path>] [--yes]`: convert a Markdown checkbox task list into format version 1 with a preview, a `<name>.pre-import` backup, and a `todo check` plus task-count proof of the result (`R-IMP-1`).
- Claims tagged with an agent session: `claim`, `next --claim` and `unblock` write `- session: <id>` from `--session`, `TODO_SESSION` or `CLAUDE_CODE_SESSION_ID`; `release --session <id>` releases every claim of that session; `todo hooks install` adds a Claude Code `SessionEnd` hook (the hidden command `todo session-end`) that does this when a session ends; `hooks uninstall` removes it (`R-CLAIM-7`).
- `todo completions <shell>`: tab-completion scripts for powershell, bash, zsh, fish and elvish, generated with `clap_complete` (new dependency, `NFR-9`); hidden commands are left out (`R-OUT-10`).

### Changed
- The `session` field is written right after `claimed` (format.md §10); the global option `--session <ID>` is new.
- `todo hooks install` now installs three hooks (`SessionStart`, `PreToolUse` and `SessionEnd`); run it again in a project to add the new one. The release `todo.exe` is 3.1 MB.
- Tests run `todo` without `TODO_SESSION` and `CLAUDE_CODE_SESSION_ID`, so they give the same results inside Claude Code.

## [0.3.0] - 2026-11-15

### Added
- `todo apply <file|->`: run multiple operations from JSON lines in one locked, all-or-nothing step with a single snapshot (`R-WRITE-15`).
- `todo check --fix`: mechanical repairs only (canonical IDs and separators, missing `status: open`, leftover temporary files, outdated rules blocks) while still reporting everything else (`R-CHECK-2`).
- `todo search <text> [--archive]`: search task titles, fields, and notes (`R-READ-6`).
- Write journal (`journal.jsonl`) and `todo log <task>`: record every write with timestamp, agent, command, arguments, tasks, and before/after hashes (`R-HIST-4`, `R-READ-7`).
- `todo edit --agent <name>`: acquire a manual lease, open `VISUAL`/`EDITOR`/Notepad, run `check`, record a snapshot, and end the lease (`R-LOCK-8`).
- `done` and `drop` now list tasks whose last open dependency was just satisfied (`R-DEP-4`).
- `todo hooks install/uninstall` and `todo guard`: Claude Code `SessionStart` (`todo summary`) and `PreToolUse` (`todo guard`) hooks with backup, formatting preservation, and PowerShell compatibility (`R-AGENT-4`).
- `todo skill install`: generate `.claude/skills/todo/SKILL.md` from the built-in rules text (`R-AGENT-5`).
- `todo --version`: include the build commit hash (`REL-7`).
- Synced-folder warning in `where` and write commands when `TODO.md` is inside OneDrive or Dropbox (`NFR-12`).
- Terminal-only ANSI colour output, disabled when piped or with `NO_COLOR` set (`R-OUT-9`).

## [0.2.0] - 2026-11-15

### Added
- `todo where`: print resolved `TODO.md`, state folder, archive, and config paths (`R-FIND-6`).
- `todo summary`: compact session-start overview capped at 40 lines (`R-READ-5`).
- `todo check`: validate format, dependencies, cycles, claims, config values, leftover temp files, and managed rules blocks (`R-CHECK-1`, `R-DEP-3`).
- `todo history`, `todo diff`, `todo restore`: numbered pre-write snapshots with `snapshots_keep` pruning and locked restore (`R-HIST-2`).
- Outside-edit detection: hashes recorded in `last-write.json`, unexpected edits snapshotted and warned once, lease edits snapshotted without warning (`R-HIST-3`).
- `todo archive`: move `done` and `dropped` tasks (optionally `--older-than DAYS`) to `TODO-archive.md` under matching sections (`R-ARCH-1`).
- `todo reopen`, `todo move`, `todo ask`, `todo answer`, `todo release --stale/--all`, `todo add --from`, and `-` / `@path` text inputs.
- `--dry-run` unified diff previews for write commands and `--yes` confirmation for bulk commands (`R-EDIT-10`, `R-WRITE-14`).
- `todo.toml` project configuration (`R-CFG-2`) and title-substring matching (`R-ID-4`).
- `todo init`, `todo agents install`, and `todo agents check` (`R-AGENT-2`, `R-AGENT-3`).
- `docs/json.md` JSON and error code reference (`REL-5`), plus automated release workflow (`REL-6`).

## [0.1.0] - 2026-11-14

### Added
- Initial release of `todo` (`todo.exe`) with line-preserving `TODO.md` parser and verified whole-line editor (`R-EDIT-1`, `R-EDIT-7`, `R-EDIT-8`).
- Exclusive OS file locking, manual editing leases (`lock`, `unlock`, `status`), and atomic crash-safe writes (`R-LOCK-1..8`, `R-IO-1..5`).
- Core read and write commands: `list`, `show`, `next`, `add`, `claim`, `release`, `done`, `drop`, `block`, `unblock`, `note`, `set`, `help`, `--version`.
- Git worktree discovery (`R-FIND-1..5`), `--json` output envelopes (`R-OUT-1..8`), and built-in agent rules (`todo help agents`, `R-AGENT-1`).
- MIT license (`LICENSE`), README, and CI workflow (Windows & Linux).
