//! Helpers for the tests of the `why` field.
#![allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use crate::common::{clean_todo_command, run_todo};
use std::io::Write;
use std::path::Path;
use std::process::{Output, Stdio};

/// Test clock (`TODO_TEST_NOW`, test-hooks builds): notes written by the tool are dated 2026-11-18.
pub const NOW: &str = "2026-11-18T10:00:00+01:00";

/// One section with T-001: a priority line with `type` and `area`, `problem` and `accept`, no `why`.
pub const BASE: &str = "<!-- TEST FIXTURE: invented data, not a real task list -->\n\
## Tasks\n\n\
### T-001 · Render the first frame\n\
- status: open\n\
- owner: —\n\
- priority: P1 · type: feature · area: renderer\n\
- problem: nothing is drawn yet\n\
- accept: a frame is written to disk\n";

pub const TRICKY: &str = r#"Keep "double", 'single', `backticks`, and $env:VAR $(sub) intact!"#;

/// Runs `todo` with the test clock set and `stdin_data` on standard input.
pub fn run_stdin(home: &Path, work: &Path, args: &[&str], stdin_data: &str) -> Output {
    let mut child = clean_todo_command(home, work)
        .args(args)
        .env("TODO_TEST_NOW", NOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn todo");
    child
        .stdin
        .take()
        .expect("todo stdin")
        .write_all(stdin_data.as_bytes())
        .expect("write todo stdin");
    child.wait_with_output().expect("wait for todo")
}

/// Runs `todo` with the test clock set.
pub fn run_at_now(home: &Path, work: &Path, args: &[&str]) -> Output {
    run_todo(home, work, args, &[("TODO_TEST_NOW", NOW)]).expect("run todo")
}

/// The file after a write. These fixtures have no format line, so the first write migrates them
/// (format.md §18): the format line goes first, then the running tool stamp (R-VER-1), as
/// `stamped` in tests/cmd_milestone.rs does.
pub fn stamped(text: &str) -> String {
    format!(
        "<!-- todo-format: 3 -->\n<!-- todo-tool: {} -->\n{text}",
        env!("CARGO_PKG_VERSION")
    )
}
