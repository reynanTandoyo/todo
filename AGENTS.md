# Working on this repository

`todo` is a Rust command-line tool (`todo.exe`) that lets several agents and people share one
`TODO.md` task list safely. This repository stands alone.

## Read first

- [`docs/requirements.md`](docs/requirements.md): what to build. Requirement IDs such as `R-LOCK-3`
  are referenced everywhere. Decisions D1–D18 are final.
- [`docs/format.md`](docs/format.md): the `TODO.md` format. The parser must follow it exactly.
- [`TODO.md`](TODO.md): the work plan. Each task lists the requirements it covers (`reqs:`), the
  tasks that must be finished first (`depends:`) and the check that proves it is done (`accept:`).

## How to work

1. Run `todo summary`, then take work with `todo next --claim --agent <your name>` (or
   `todo claim T-0xx --agent <your name>`). Every agent uses its own unique name.
2. `TODO.md` is changed only through `todo` (the rules are in the block at the end of this file).
   Never edit it directly; several agents may be working at once.
3. Build what the task's `reqs` and `accept` lines say, nothing more. If a requirement turns out to
   be wrong or unclear, fix `docs/requirements.md` (and `docs/format.md`) in the same commit, keep
   existing IDs stable, and say so with `todo note`.
4. When every check below passes, commit: one commit per task, starting with its ID
   (`T-002: line model with verified writes`).
5. Then `todo done T-0xx --agent <your name> --commit HEAD --note "<what changed>"`.
6. Never push. The owner decides when to push. This holds during a delivery cycle too, although
   the phase block below says "push directly": this repository works on `main` only, and the
   local `main` tracks no upstream, so `phase land` never pushes.

While a delivery cycle runs (`phase status` shows a phase other than OFF or DONE), `phase` replaces
steps 1, 4 and 5: the orchestrator follows `phase help orchestrator` and starts every worker with
`phase dispatch <id>`; a worker follows `phase help worker`, commits its task on its branch and
finishes with `phase land <id>`. In CODE nobody runs `cargo test` or `cargo build` (`phase guard`
blocks them; `cargo fmt`, `cargo check` and `cargo clippy` are allowed). The checks then run for the
whole cycle in TEST, through `phase run test`: the format check and both clippy calls as test stages,
then `phase test-changed`, which runs the tests that the changes need, then the tasks' `verify` lines.
Never write another test selection. `phase test-changed --dry-run` shows what it would run.

## Checks

All must pass before a task counts as done:

```
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
```

CI also runs clippy for Linux. To check that locally:
`cargo clippy --target x86_64-unknown-linux-gnu --all-targets --all-features -- -D warnings`
(once: `rustup target add x86_64-unknown-linux-gnu`).

## Code rules

- Rust 1.89 or newer, edition 2024. Only the dependencies approved in NFR-9; anything else needs a
  reason in the commit message.
- No `unwrap`, `expect` or `panic!` outside tests. Every failure becomes an error with a code and an
  exit code (R-OUT-2, R-OUT-3).
- Don't write command output with `println!`, which crashes when a pipe closes (R-OUT-7).
- Never rebuild `TODO.md` from parsed data. Change whole lines, keep every other byte (R-EDIT-1).
- Windows first: paths with spaces and non-ASCII characters must work. Show examples in PowerShell.

## Test rules

- Fixtures in `tests/fixtures/` are invented, and each starts with
  `<!-- TEST FIXTURE: invented data, not a real task list -->`. Never copy a real task list into
  this repository.
- Tests run in temporary folders and never read or write this repository's own `TODO.md`.
- `.gitattributes` keeps fixture line endings exactly as written; don't change that.

## Building

`cargo build --release` produces `target\release\todo.exe`. The C runtime is linked in
(`.cargo/config.toml`), so the program runs on a PC without Visual C++ installed.

## Tools this repository needs

Working here needs three programs on `PATH`. The `todo` program itself needs none of them to run;
these are for the work on this repository.

- `todo` 1.0 or newer, the released one: it manages `TODO.md`. `todo help update` prints how to
  install it.
- `dossier` 1.3.1 or newer: it manages the `DOSSIER` folder, and the Claude Code hooks in
  `.claude/settings.json` call it (`dossier brief`, `dossier guard`, `dossier after`). Releases:
  <https://github.com/reynanTandoyo/dossier/releases>; copy `dossier.exe` into a folder on `PATH`.
  Check with `dossier --version`.
- `phase` 2.3.0 or newer: it runs the delivery cycle set in `phase.toml`, and the hooks in
  `.claude/settings.json` and `.agents/hooks.json` call it (`phase guard`, `phase status`).
  Releases: <https://github.com/reynanTandoyo/phase/releases>; copy `phase.exe` into a folder on
  `PATH`. Check with `phase --version`.

<!-- todo:begin -->
# Working with TODO.md

- Never edit `TODO.md` or `TODO-archive.md` directly; always use `todo`.
- Use one unique agent name per agent: `--agent <name>` or `TODO_AGENT`.
- Exit code `1`: someone else has the task, or a rule refused the change; pick another task.
- Exit code `3`: the lock or lease is busy; run the same command again.
- Before you start a task, read the goals of the milestones above it (`todo show <id>` prints them).
- Start every commit message with the task ID, such as `T-012: short summary`.
- Workers: run `todo help worker`.
- Planner: run `todo help planner`.
<!-- todo:end -->

<!-- dossier:begin -->
# Working with the dossier

- What was decided, assumed, found and learned is in the `DOSSIER` folder. Never edit files there directly; use the `dossier` commands.
- Your first edit of a file may be refused with a list of entries in force for it. That is not an error: read them, then make the same edit again.
- Decisions in force bind you: if your task contradicts one, stop and say so; never work around it.
- Workers: run `dossier help worker`.
- Planner: run `dossier help planner`.
<!-- dossier:end -->

<!-- phase:begin -->
## Delivery cycle (phase)

phase enforces this repository's delivery cycle: CODE -> TEST -> BUILD -> LIVE_TEST -> DONE.

- Orchestrator: run `phase help orchestrator` and follow it.
- Worker: run `phase help worker` and follow it.
- While a cycle runs (from `phase start` until `phase finish`), task workers start only through `phase dispatch <task-id>`, which sets the model and effort for the task's level. Never start a task worker any other way.
- Tests are chosen by `phase test-changed`. Never write your own selection and never set a whole-suite `test_cmd`.
- Before you write, change or plan tests, run `phase help tests` and follow it. This holds with no cycle running too.
- With no cycle running (`phase status` shows OFF or DONE), the other rules do not apply: work normally, edit, commit and push directly, without dispatching workers.
<!-- phase:end -->
