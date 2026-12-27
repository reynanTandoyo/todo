//! Helpers for the tests of the combined priority line.
#![allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use crate::common::{run_todo, stderr_text, stdout_text};
use std::path::Path;
use std::process::Output;

pub const MARKER: &str = "<!-- TEST FIXTURE: invented data, not a real task list -->";

/// A TODO.md with one `## Tasks` section that holds `body`.
pub fn doc(body: &str) -> String {
    format!("{MARKER}\n<!-- todo-format: 1 -->\n\n## Tasks\n\n{body}")
}

/// The same file after a write: migrated to the current format (R-MIG-1), with the running tool stamp
/// directly after the format line (R-VER-1).
pub fn written(body: &str) -> String {
    format!(
        "{MARKER}\n<!-- todo-format: 3 -->\n<!-- todo-tool: {} -->\n\n## Tasks\n\n{body}",
        env!("CARGO_PKG_VERSION")
    )
}

/// Runs `todo` with `args` and succeeds, returning its output.
pub fn ok(home: &Path, work: &Path, args: &[&str]) -> Output {
    let out = run_todo(home, work, args, &[]).unwrap();
    assert!(
        out.status.success(),
        "{args:?} failed:\n{}{}",
        stdout_text(&out),
        stderr_text(&out)
    );
    out
}
