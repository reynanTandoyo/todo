//! CLI tests for verify --wave --jobs and verify_jobs (R-VERIFY-9, GitHub issue 16).
//!
//! The checks are invented commands that wait for each other through marker files in the project
//! folder. Two checks that each wait for the other to have started pass only when they run at the
//! same time. Each runs on the default shell of the platform, so the same test passes on Windows and
//! Linux.

mod common;

use std::path::Path;
use std::process::Output;

use tempfile::TempDir;

use common::{
    FIXTURE_MARKER, read_text, run_todo, setup_proj, stderr_text, stdout_text, write_toml,
};

/// The clock of every command in these tests (the `TODO_TEST_NOW` hook), so note dates are fixed.
const NOW: &str = "2026-11-15T12:00:00+01:00";

/// The todo.toml of the waiting tests: a wave, and a check that may wait for a minute.
const WAVE_TOML: &str = "verify_when = \"wave\"\nverify_timeout_seconds = 60\n";

/// Runs `todo` in `work` at the test clock.
fn todo(home: &Path, work: &Path, args: &[&str]) -> Output {
    run_todo(home, work, args, &[("TODO_TEST_NOW", NOW)]).unwrap()
}

/// A check that writes `<mine>.mark` in its folder, then waits up to `seconds` for `<other>.mark`
/// and passes only if it appeared.
fn waiting_check(mine: &str, other: &str, seconds: u32) -> String {
    let tries = seconds * 10;
    if cfg!(windows) {
        format!(
            "Set-Content -Path {mine}.mark -Value ok; $i = 0; while (-not (Test-Path {other}.mark) -and $i -lt {tries}) {{ Start-Sleep -Milliseconds 100; $i++ }}; if (Test-Path {other}.mark) {{ exit 0 }} else {{ exit 1 }}"
        )
    } else {
        format!(
            "echo ok > {mine}.mark; i=0; while [ ! -f {other}.mark ] && [ $i -lt {tries} ]; do sleep 0.1; i=$((i+1)); done; [ -f {other}.mark ]"
        )
    }
}

/// A check that prints nothing, waits two seconds and passes.
fn slow_pass() -> &'static str {
    if cfg!(windows) {
        "Start-Sleep -Seconds 2; exit 0"
    } else {
        "sleep 2; exit 0"
    }
}

/// A check that passes on this platform's default shell.
fn pass_check() -> &'static str {
    "exit 0"
}

/// One task block: the heading, then one `- field` line per entry.
fn block(id: &str, title: &str, fields: &[&str]) -> String {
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
fn file(blocks: &[String]) -> String {
    let mut text = format!("{FIXTURE_MARKER}\n# Fixture\n\n## Now\n\n");
    for b in blocks {
        text.push_str(b);
    }
    text
}

/// A done task of alice with `verify` as its check and a note that says it was added.
fn done_task(id: &str, verify: &str) -> String {
    let verify = format!("verify: {verify}");
    block(
        id,
        "Done task",
        &[
            "status: done",
            "owner: alice",
            "priority: P1 · difficulty: 2",
            &verify,
            "note (2026-11-15, alice): added",
        ],
    )
}

/// T-001 with check A and T-002 with check B: each waits up to `seconds` for the other's marker file.
fn two_waiting_tasks(seconds: u32) -> String {
    file(&[
        done_task("T-001", &waiting_check("a", "b", seconds)),
        done_task("T-002", &waiting_check("b", "a", seconds)),
    ])
}

#[test]
fn two_jobs_run_two_commands_at_once() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &two_waiting_tasks(20));
    write_toml(&work, WAVE_TOML);

    let out = todo(
        &home,
        &work,
        &["verify", "--wave", "--jobs", "2", "--agent", "planner"],
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout: {}; stderr: {}",
        stdout_text(&out),
        stderr_text(&out)
    );
    let text = read_text(&todo_file);
    assert_eq!(text.matches("- verified:").count(), 2, "{text}");
}

#[test]
fn verify_jobs_in_todo_toml_runs_commands_at_once() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &two_waiting_tasks(20));
    write_toml(&work, &format!("{WAVE_TOML}verify_jobs = 2\n"));

    let out = todo(&home, &work, &["verify", "--wave", "--agent", "planner"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout: {}; stderr: {}",
        stdout_text(&out),
        stderr_text(&out)
    );
    let text = read_text(&todo_file);
    assert_eq!(text.matches("- verified:").count(), 2, "{text}");
}

#[test]
fn jobs_one_runs_one_after_another() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &two_waiting_tasks(5));
    write_toml(&work, WAVE_TOML);

    // A runs first and waits for B, which has not started yet, so A fails and is given back. B
    // then finds A's marker file and passes. A always waits its whole time here, so the time is
    // short, but long enough for B to start if both ran at once.
    let out = todo(
        &home,
        &work,
        &["verify", "--wave", "--jobs", "1", "--agent", "planner"],
    );
    assert_eq!(
        out.status.code(),
        Some(1),
        "stdout: {}; stderr: {}",
        stdout_text(&out),
        stderr_text(&out)
    );
    let shown = stdout_text(&out);
    assert!(shown.contains("failed: T-001"), "{shown}");
    let text = read_text(&todo_file);
    assert_eq!(text.matches("- verified:").count(), 1, "{text}");
    assert_eq!(text.matches("- status: blocked").count(), 1, "{text}");
}

#[test]
fn jobs_zero_is_a_usage_error() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &two_waiting_tasks(20));
    write_toml(&work, WAVE_TOML);
    let before = read_text(&todo_file);

    let out = todo(
        &home,
        &work,
        &["verify", "--wave", "--jobs", "0", "--agent", "planner"],
    );
    assert_eq!(out.status.code(), Some(2), "stderr: {}", stderr_text(&out));
    assert_eq!(read_text(&todo_file), before);
}

#[test]
fn the_summary_stays_in_file_order_with_jobs() {
    let tmp = TempDir::new().unwrap();
    let body = file(&[
        done_task("T-001", slow_pass()),
        done_task("T-002", pass_check()),
    ]);
    let (home, work, _todo_file) = setup_proj(&tmp, &body);
    write_toml(&work, WAVE_TOML);

    let out = todo(
        &home,
        &work,
        &["verify", "--wave", "--jobs", "2", "--agent", "planner"],
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout: {}; stderr: {}",
        stdout_text(&out),
        stderr_text(&out)
    );
    let shown = stdout_text(&out);
    assert!(shown.contains("passed: T-001, T-002"), "{shown}");
}
