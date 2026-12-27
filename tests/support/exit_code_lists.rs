//! The invented task lists of the error cases in `support/exit_code_cases.rs`.
#![allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]

pub const BASE_BODY: &str = "\
<!-- TEST FIXTURE: invented data, not a real task list -->
<!-- todo-format: 2 -->
# Fixture

## Now

### T-001 · First task
- status: open
- owner: —
- priority: P1
";

/// One open task with a `verify` line that always fails, on any shell (`exit 1`).
pub const VERIFY_BODY: &str = "\
<!-- TEST FIXTURE: invented data, not a real task list -->
<!-- todo-format: 2 -->
# Fixture

## Now

### T-001 · First task
- status: open
- owner: —
- priority: P1 · difficulty: 2
- verify: exit 1
";

pub const LONG_VERIFY_BODY: &str = "\
<!-- TEST FIXTURE: invented data, not a real task list -->
<!-- todo-format: 2 -->
# Fixture

## Now

### T-001 · First task
- status: claimed
- owner: alice
- claimed: 2026-11-15T11:30:00+01:00
- priority: P1 · difficulty: 2
- verify: echo pnpm build
";

pub const AMBIGUOUS_BODY: &str = "\
<!-- TEST FIXTURE: invented data, not a real task list -->
<!-- todo-format: 2 -->
# Fixture

## Now

### T-001 · First task
- status: open
- owner: —
- priority: P1

### T-002 · First job
- status: open
- owner: —
- priority: P2
";

/// Two sections, `Now` and `Later`, with no `default_section` in `todo.toml`.
pub const TWO_SECTIONS_BODY: &str = "\
<!-- TEST FIXTURE: invented data, not a real task list -->
<!-- todo-format: 2 -->
# Fixture

## Now

## Later
";

/// Two sections that the name `Next` matches, so `--section Next` is ambiguous (`AMBIGUOUS_SECTION`).
pub const TWO_NEXT_BODY: &str = "\
<!-- TEST FIXTURE: invented data, not a real task list -->
<!-- todo-format: 2 -->
# Fixture

## Next steps

## Next release
";

pub const CONFLICT_BODY: &str = "\
<!-- TEST FIXTURE: invented data, not a real task list -->
<!-- todo-format: 2 -->
# Broken

## Now

<<<<<<< HEAD
### T-001 · Conflicted
- status: open
- owner: —
- priority: P1
=======
### T-001 · Conflicted
- status: done
- owner: —
- priority: P1
>>>>>>> branch
";

pub const NEWER_BODY: &str = "\
<!-- TEST FIXTURE: invented data, not a real task list -->
<!-- todo-format: 4 -->
<!-- todo-tool: 0.9.0 -->
# Newer

## Now
";

/// `todo.toml` that does not wait for the write lock or a lease.
pub const NO_WAIT: &str = "lock_wait_seconds = 0\n";

/// Task T-001 names the folder `src/`, so a commit that changes `other.txt` is outside it.
pub const SCOPE_BODY: &str = "\
<!-- TEST FIXTURE: invented data, not a real task list -->
<!-- todo-format: 3 -->
## Queue

### T-001 · Scoped task
- status: open
- owner: —
- priority: P1
- difficulty: 1
- files: src/
";

/// Two open tasks that name the same file, so one claim blocks the other (`FILES_BUSY`, R-SCOPE-1).
pub const FILES_BODY: &str = "\
<!-- TEST FIXTURE: invented data, not a real task list -->
<!-- todo-format: 3 -->
# Fixture

## Now

### T-001 · First task
- status: open
- owner: —
- priority: P1 · difficulty: 2
- files: src/a.c

### T-002 · Second task
- status: open
- owner: —
- priority: P1 · difficulty: 2
- files: src/a.c
";

/// `add` of a second task in `Now`, as `agent` (the arguments after `--json --file`).
pub const ADD_SECOND_TASK: &[&str] = &[
    "--agent",
    "alice",
    "add",
    "--title",
    "Second task",
    "--priority",
    "P2",
    "--difficulty",
    "3",
    "--section",
    "Now",
];
