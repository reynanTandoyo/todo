//! Helpers for the tests of the difficulty field.
#![allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use crate::common::{run_todo, stderr_text, stdout_text};
use std::path::Path;
use std::process::Output;

pub const MARKER: &str = "<!-- TEST FIXTURE: invented data, not a real task list -->";

/// A TODO.md with one `## Tasks` section that holds `body`.
pub fn doc(body: &str) -> String {
    format!("{MARKER}\n<!-- todo-format: 1 -->\n\n## Tasks\n\n{body}")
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

/// Runs `todo` with `args` and expects a refusal with exit code 1.
pub fn refused(home: &Path, work: &Path, args: &[&str]) -> Output {
    let out = run_todo(home, work, args, &[]).unwrap();
    assert_eq!(
        out.status.code(),
        Some(1),
        "{args:?} should be refused:\n{}{}",
        stdout_text(&out),
        stderr_text(&out)
    );
    out
}
