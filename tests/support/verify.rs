//! Helpers for the tests of the checks that `done`, `verify` and `apply` run: invented commands that
//! pass, fail or outlive a short timeout, on the default shell of the platform.
#![allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use crate::common::{FIXTURE_MARKER, parse_json, run_todo, stderr_text, stdout_text};
use std::path::Path;
use std::process::Output;

/// The clock of every command in these tests (the `TODO_TEST_NOW` hook), so note dates are fixed.
pub const NOW: &str = "2026-11-15T12:00:00+01:00";

/// Runs `todo` in `work` at the test clock.
pub fn todo(home: &Path, work: &Path, args: &[&str]) -> Output {
    run_todo(home, work, args, &[("TODO_TEST_NOW", NOW)]).unwrap()
}

/// The file text without the stamp lines that a write adds at the top, so the expected text does
/// not depend on the tool version.
pub fn without_stamps(text: &str) -> String {
    text.split_inclusive('\n')
        .filter(|line| {
            !line.starts_with("<!-- todo-format:") && !line.starts_with("<!-- todo-tool:")
        })
        .collect()
}

/// A check that passes on this platform's default shell.
pub fn pass_check() -> &'static str {
    "exit 0"
}

/// A check that prints `message` and fails with exit code 1.
pub fn fail_check(message: &str) -> String {
    if cfg!(windows) {
        format!("Write-Output \"{message}\"; exit 1")
    } else {
        format!("echo \"{message}\"; exit 1")
    }
}

/// A check that runs for 30 seconds, longer than any timeout the tests set.
pub fn slow_check() -> &'static str {
    if cfg!(windows) {
        "Start-Sleep -Seconds 30"
    } else {
        "exec sleep 30"
    }
}

/// A check that writes `file` in its folder and passes.
pub fn marker_check(file: &str) -> String {
    if cfg!(windows) {
        format!("Set-Content -Path {file} -Value ok")
    } else {
        format!("echo ok > {file}")
    }
}

/// One task block: the heading, then one `- field` line per entry.
pub fn block(id: &str, title: &str, fields: &[&str]) -> String {
    let mut text = format!("### {id} · {title}\n");
    for field in fields {
        text.push_str("- ");
        text.push_str(field);
        text.push('\n');
    }
    text.push('\n');
    text
}

/// A TODO.md with the fixture marker and the given blocks, under one `##` section.
pub fn file(blocks: &[String]) -> String {
    let mut text = format!("{FIXTURE_MARKER}\n# Fixture\n\n## Now\n\n");
    for b in blocks {
        text.push_str(b);
    }
    text
}

/// T-001 claimed by alice, with `verify` as its check and a note that says it was added.
pub fn claimed_with_verify(verify: &str) -> String {
    let verify = format!("verify: {verify}");
    file(&[block(
        "T-001",
        "Build the parser",
        &[
            "status: claimed",
            "owner: alice",
            "claimed: 2026-11-15T10:00+01:00",
            "priority: P1 · difficulty: 2",
            &verify,
            "note (2026-11-15, alice): added",
        ],
    )])
}

/// Parses the `--json` error object of a failed command and checks its code and exit code.
pub fn assert_json_error(out: &Output, code: &str, exit: i32) -> serde_json::Value {
    assert_eq!(
        out.status.code(),
        Some(exit),
        "exit code; stdout: {}; stderr: {}",
        stdout_text(out),
        stderr_text(out)
    );
    let json = parse_json(&out.stdout);
    assert_eq!(json["ok"], false, "{json}");
    assert_eq!(json["error"]["code"], code, "{json}");
    json
}
