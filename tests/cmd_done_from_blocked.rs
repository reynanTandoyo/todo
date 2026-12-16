//! CLI tests for `done --from-blocked`: a task blocked on purpose closes in one step
//! (R-WRITE-22; GitHub issue 9).

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;

use tempfile::TempDir;

use common::{FIXTURE_MARKER, read_text, run_todo, setup_proj, stderr_text};

const NOW: &str = "2026-11-15T12:00:00+01:00";

fn project(tmp: &TempDir, status: &str) -> (PathBuf, PathBuf, PathBuf) {
    let text = format!(
        "{FIXTURE_MARKER}<!-- todo-format: 3 -->\n## Queue\n\n### T-001 · Live check\n- status: {status}\n- priority: P1\n- note (2026-11-14, planner): blocked \u{2014} waits for the installed build\n"
    );
    setup_proj(tmp, &text)
}

fn done(home: &Path, work: &Path, agent: &str, extra: &[&str]) -> Output {
    let mut args = vec![
        "done",
        "T-001",
        "--agent",
        agent,
        "--note",
        "checked by hand",
    ];
    args.extend_from_slice(extra);
    run_todo(home, work, &args, &[("TODO_TEST_NOW", NOW)]).unwrap()
}

#[test]
fn from_blocked_closes_a_blocked_task_in_one_step_and_records_why_it_was_blocked() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = project(&tmp, "blocked");
    let out = done(&home, &work, "alice", &["--from-blocked"]);
    assert!(out.status.success(), "{}", stderr_text(&out));
    let text = read_text(&todo_file);
    assert!(text.contains("- status: done"), "{text}");
    assert!(text.contains("- owner: alice"), "{text}");
    assert!(!text.contains("- claimed:"), "{text}");
    let unblocked = text
        .find("unblocked \u{2014} closed from blocked: waits for the installed build")
        .unwrap_or_else(|| panic!("no unblocked note: {text}"));
    let finished = text
        .find("done \u{2014} checked by hand")
        .expect("done note");
    assert!(unblocked < finished, "the blocked note comes first: {text}");
}

#[test]
fn a_blocked_task_without_the_flag_is_still_refused() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = project(&tmp, "blocked");
    let before = read_text(&todo_file);
    let out = done(&home, &work, "alice", &[]);
    assert_eq!(out.status.code(), Some(1), "{}", stderr_text(&out));
    assert_eq!(read_text(&todo_file), before);
}

#[test]
fn the_flag_is_refused_on_a_task_that_is_not_blocked() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = project(&tmp, "open");
    let before = read_text(&todo_file);
    let out = done(&home, &work, "alice", &["--from-blocked"]);
    assert_eq!(out.status.code(), Some(1), "{}", stderr_text(&out));
    assert!(
        stderr_text(&out).contains("is open"),
        "{}",
        stderr_text(&out)
    );
    assert_eq!(read_text(&todo_file), before);
}
