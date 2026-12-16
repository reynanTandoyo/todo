//! CLI tests for hand checks: a `verify` line that starts with `manual` is recorded by `done` and
//! skipped by the wave, never run in a shell (R-VERIFY-7; GitHub issue 6).

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;

use tempfile::TempDir;

use common::{
    FIXTURE_MARKER, parse_json, read_text, run_todo, setup_proj, stderr_text, stdout_text,
};

const NOW: &str = "2026-11-15T12:00:00+01:00";

fn todo(home: &Path, work: &Path, args: &[&str]) -> Output {
    run_todo(home, work, args, &[("TODO_TEST_NOW", NOW)]).unwrap()
}

/// T-001 is claimed by alice with `verify`; T-002 is done with a hand check and no `verified`
/// line; T-003 is done with a failing command and no `verified` line.
fn project(tmp: &TempDir, verify: &str) -> (PathBuf, PathBuf, PathBuf) {
    let text = format!(
        "{FIXTURE_MARKER}<!-- todo-format: 3 -->\n## Queue\n\n### T-001 · A hand step\n- status: claimed\n- owner: alice\n- claimed: 2026-11-15T11:30:00+01:00\n- priority: P1\n- verify: {verify}\n\n### T-002 · Done by hand\n- status: done\n- owner: alice\n- priority: P1\n- verify: manual: follow the steps on Windows 11\n\n### T-003 · Done by command\n- status: done\n- owner: alice\n- priority: P1\n- verify: exit 1\n"
    );
    setup_proj(tmp, &text)
}

#[test]
fn done_records_a_hand_check_and_runs_no_shell() {
    for line in [
        "Manual on the installed app (Windows 11); macOS not checkable on this host.",
        "manual: follow the steps on Windows 11 with the app installed",
        "MANUAL",
    ] {
        let tmp = TempDir::new().unwrap();
        let (home, work, todo_file) = project(&tmp, line);
        let out = todo(
            &home,
            &work,
            &["done", "T-001", "--agent", "alice", "--json"],
        );
        assert!(out.status.success(), "{line}: {}", stderr_text(&out));
        assert_eq!(parse_json(&out.stdout)["data"]["check"], "manual", "{line}");
        let text = read_text(&todo_file);
        assert!(text.contains("manual check, confirmed by alice"), "{text}");
        assert!(!text.contains("- verified: "), "{text}");
        assert!(
            !stderr_text(&out).contains("not recognized"),
            "{}",
            stderr_text(&out)
        );
    }
}

#[test]
fn done_text_says_the_check_was_a_hand_check() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = project(&tmp, "manual: look at it");
    let out = todo(&home, &work, &["done", "T-001", "--agent", "alice"]);
    assert!(out.status.success(), "{}", stderr_text(&out));
    assert!(
        stdout_text(&out).contains("verify: manual (a hand check, not run)"),
        "{}",
        stdout_text(&out)
    );
}

#[test]
fn a_word_that_only_starts_with_manual_is_still_a_command() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = project(&tmp, "manualtest-does-not-exist");
    let out = todo(&home, &work, &["done", "T-001", "--agent", "alice"]);
    assert_eq!(out.status.code(), Some(1), "{}", stderr_text(&out));
}

#[test]
fn the_wave_skips_hand_checks_lists_them_and_still_gives_back_failures() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = project(&tmp, "exit 0");
    let out = todo(
        &home,
        &work,
        &[
            "verify", "--wave", "--agent", "planner", "--force", "--json",
        ],
    );
    assert_eq!(out.status.code(), Some(1), "{}", stderr_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(
        json["data"]["manual"],
        serde_json::json!(["T-002"]),
        "{json}"
    );
    assert_eq!(json["data"]["checked"], 1, "{json}");
    let text = read_text(&todo_file);
    // T-002 stays done; only T-003, a real failing command, was given back.
    assert_eq!(text.matches("- status: blocked").count(), 1, "{text}");
    assert!(
        text.contains("### T-002 · Done by hand\n- status: done"),
        "{text}"
    );

    let out = todo(&home, &work, &["verify", "T-002", "--agent", "planner"]);
    assert_eq!(out.status.code(), Some(5), "{}", stderr_text(&out));
    assert!(
        stderr_text(&out).contains("hand check"),
        "{}",
        stderr_text(&out)
    );
}
