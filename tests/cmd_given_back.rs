//! CLI tests for tasks that `todo verify --wave` gave back: closing them again, the list filter and
//! the retry (R-VERIFY-2, R-VERIFY-5, R-WRITE-21; GitHub issue 4).

mod common;
#[path = "support/git.rs"]
mod git_support;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use tempfile::TempDir;

use common::{
    FIXTURE_MARKER, git, parse_json, read_text, run_todo, setup_proj, stderr_text, stdout_text,
};
use git_support::init;

const NOW: &str = "2026-11-15T12:00:00+01:00";

fn todo(home: &Path, work: &Path, args: &[&str]) -> Output {
    run_todo(home, work, args, &[("TODO_TEST_NOW", NOW)]).unwrap()
}

/// A check that prints three lines and fails.
fn fail_check() -> &'static str {
    if cfg!(windows) {
        "Write-Output 'first'; Write-Output 'second'; Write-Output 'the real error'; exit 1"
    } else {
        "echo first; echo second; echo 'the real error'; exit 1"
    }
}

/// A repository whose one commit changed `src/a.rs` (inside the task's files) and `src/other.rs`
/// (outside them), and a TODO.md with the done task T-001 that holds this commit.
fn project(tmp: &TempDir, verify: &str) -> (PathBuf, PathBuf, PathBuf, String) {
    let (home, work, todo_file) = setup_proj(
        tmp,
        &format!(
            "{FIXTURE_MARKER}<!-- todo-format: 3 -->\n## Queue\n\n### T-001 · Fix the thing\n- status: open\n"
        ),
    );
    init(&work);
    for rel in ["src/a.rs", "src/other.rs"] {
        let path = work.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "x\n").unwrap();
    }
    git(&work, &["add", "-A"]);
    git(
        &work,
        &[
            "-c",
            "user.name=x",
            "-c",
            "user.email=x@example.invalid",
            "commit",
            "-q",
            "-m",
            "T-001: work",
        ],
    );
    let hash = git(&work, &["rev-parse", "HEAD"]);
    let text = format!(
        "{FIXTURE_MARKER}<!-- todo-format: 3 -->\n## Queue\n\n### T-001 · Fix the thing\n- status: done\n- owner: alice\n- priority: P1\n- difficulty: 2\n- files: src/a.rs\n- commit: {hash}\n- verify: {verify}\n"
    );
    fs::write(&todo_file, text).unwrap();
    // The commit holds TODO.md too, so the folder has nothing uncommitted.
    git(&work, &["add", "-A"]);
    git(
        &work,
        &[
            "-c",
            "user.name=x",
            "-c",
            "user.email=x@example.invalid",
            "commit",
            "-q",
            "-m",
            "T-001: record",
        ],
    );
    (home, work, todo_file, hash)
}

#[test]
fn a_task_given_back_by_a_wave_is_listed_and_keeps_the_last_lines_of_the_output() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file, _) = project(&tmp, fail_check());

    let out = todo(&home, &work, &["verify", "--wave", "--agent", "planner"]);
    assert_eq!(out.status.code(), Some(1), "{}", stderr_text(&out));
    let text = read_text(&todo_file);
    assert!(text.contains("- status: blocked"), "{text}");
    assert!(
        text.contains("first | second | the real error"),
        "the note keeps the last lines: {text}"
    );

    let out = todo(&home, &work, &["list", "--given-back", "--json"]);
    assert!(out.status.success(), "{}", stderr_text(&out));
    let json = parse_json(&out.stdout);
    let tasks = json["data"]["tasks"].as_array().unwrap();
    assert_eq!(tasks.len(), 1, "{json}");
    assert_eq!(tasks[0]["id"], "T-001");

    // Without the filter the task is listed too; a task that is not given back is not.
    let out = todo(&home, &work, &["list", "--given-back"]);
    assert!(stdout_text(&out).contains("T-001"), "{}", stdout_text(&out));
}

#[test]
fn done_reuses_the_recorded_commit_of_a_task_given_back() {
    let tmp = TempDir::new().unwrap();
    // The commit changed src/other.rs, outside the task's files, so a second `done` with it
    // would be refused as OUT_OF_SCOPE without the reuse.
    let (home, work, todo_file, hash) = project(&tmp, fail_check());
    let out = todo(&home, &work, &["verify", "--wave", "--agent", "planner"]);
    assert_eq!(out.status.code(), Some(1), "{}", stderr_text(&out));

    let out = todo(
        &home,
        &work,
        &[
            "set", "T-001", "--agent", "planner", "--yes", "--verify", "exit 0",
        ],
    );
    assert!(out.status.success(), "{}", stderr_text(&out));
    let out = todo(&home, &work, &["unblock", "T-001", "--agent", "planner"]);
    assert!(out.status.success(), "{}", stderr_text(&out));

    // No --commit and no --force.
    let out = todo(&home, &work, &["done", "T-001", "--agent", "alice"]);
    assert!(out.status.success(), "{}", stderr_text(&out));
    let text = read_text(&todo_file);
    assert!(text.contains("- status: done"), "{text}");
    assert!(text.contains(&format!("- commit: {hash}\n")), "{text}");
    assert!(text.contains("- verified: "), "{text}");
}

#[test]
fn retry_given_back_closes_the_tasks_whose_check_passes_now() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file, hash) = project(&tmp, fail_check());
    let out = todo(&home, &work, &["verify", "--wave", "--agent", "planner"]);
    assert_eq!(out.status.code(), Some(1), "{}", stderr_text(&out));

    // While the check still fails, the retry reports it and writes nothing.
    let before = read_text(&todo_file);
    let out = todo(
        &home,
        &work,
        &["verify", "--retry-given-back", "--agent", "planner"],
    );
    assert_eq!(out.status.code(), Some(1), "{}", stderr_text(&out));
    assert_eq!(read_text(&todo_file), before);

    let out = todo(
        &home,
        &work,
        &[
            "set", "T-001", "--agent", "planner", "--yes", "--verify", "exit 0",
        ],
    );
    assert!(out.status.success(), "{}", stderr_text(&out));

    let out = todo(
        &home,
        &work,
        &[
            "verify",
            "--retry-given-back",
            "--agent",
            "planner",
            "--json",
        ],
    );
    assert!(out.status.success(), "{}", stderr_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["data"]["passed"][0], "T-001", "{json}");
    let text = read_text(&todo_file);
    assert!(text.contains("- status: done"), "{text}");
    assert!(text.contains("- owner: planner"), "{text}");
    assert!(text.contains(&format!("- commit: {hash}\n")), "{text}");
    assert!(text.contains("- verified: "), "{text}");
    assert!(
        text.contains("verify passed again after give-back"),
        "{text}"
    );

    // Nothing is left to retry.
    let out = todo(
        &home,
        &work,
        &["verify", "--retry-given-back", "--agent", "planner"],
    );
    assert!(out.status.success(), "{}", stderr_text(&out));
    assert!(
        stdout_text(&out).contains("nothing to retry"),
        "{}",
        stdout_text(&out)
    );
}

// ---------------------------------------------------------------------------------------------
// `verify --wave --only`, `--dry-run` and `--mark-verified` (R-VERIFY-6; GitHub issue 5)
// ---------------------------------------------------------------------------------------------

/// Three done tasks without a `verified` line: T-001 and T-002 have a check that fails, T-003 has
/// one that passes. T-004 is claimed and has no part in the checks.
fn wave_project(tmp: &TempDir) -> (PathBuf, PathBuf, PathBuf) {
    let block = |id: u32, status: &str, verify: &str| {
        format!(
            "### T-00{id} · Task {id}\n- status: {status}\n- owner: alice\n- priority: P1\n- verify: {verify}\n"
        )
    };
    let text = format!(
        "{FIXTURE_MARKER}<!-- todo-format: 3 -->\n## Queue\n\n{}\n{}\n{}\n{}",
        block(1, "done", fail_check()),
        block(2, "done", fail_check()),
        block(3, "done", "exit 0"),
        "### T-004 · Task 4\n- status: claimed\n- owner: bob\n- priority: P1\n- claimed: 2026-11-15T11:00:00+01:00\n",
    );
    setup_proj(tmp, &text)
}

#[test]
fn only_limits_the_wave_to_the_given_tasks_and_ignores_other_claims() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = wave_project(&tmp);

    // Without --only the claim of T-004 refuses the wave and nothing runs.
    let out = todo(&home, &work, &["verify", "--wave", "--agent", "planner"]);
    assert_eq!(out.status.code(), Some(1), "{}", stderr_text(&out));

    // --dry-run lists only the given tasks and changes nothing.
    let before = read_text(&todo_file);
    let out = todo(
        &home,
        &work,
        &[
            "verify",
            "--wave",
            "--only",
            "T-003",
            "--dry-run",
            "--agent",
            "planner",
            "--json",
        ],
    );
    assert!(out.status.success(), "{}", stderr_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(
        json["data"]["would_check"],
        serde_json::json!(["T-003"]),
        "{json}"
    );
    assert_eq!(read_text(&todo_file), before);

    // --only runs T-003 alone: T-001 and T-002 are not run, reopened or given back.
    let out = todo(
        &home,
        &work,
        &["verify", "--wave", "--only", "T-003", "--agent", "planner"],
    );
    assert!(out.status.success(), "{}", stderr_text(&out));
    let text = read_text(&todo_file);
    assert!(text.contains("- verified: "), "{text}");
    assert_eq!(text.matches("- status: done").count(), 3, "{text}");
    assert!(!text.contains("blocked"), "{text}");

    // Repeated and comma-separated IDs both work; a listed task that fails is given back.
    let out = todo(
        &home,
        &work,
        &[
            "verify", "--wave", "--only", "T-001", "--only", "2", "--agent", "planner",
        ],
    );
    assert_eq!(out.status.code(), Some(1), "{}", stderr_text(&out));
    assert_eq!(
        read_text(&todo_file).matches("- status: blocked").count(),
        2
    );

    // An unknown ID is refused before anything runs.
    let out = todo(
        &home,
        &work,
        &["verify", "--wave", "--only", "T-099", "--agent", "planner"],
    );
    assert_ne!(out.status.code(), Some(0), "{}", stderr_text(&out));
}

#[test]
fn a_claim_on_a_listed_task_still_refuses_the_wave() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = wave_project(&tmp);
    let out = todo(
        &home,
        &work,
        &[
            "verify",
            "--wave",
            "--only",
            "T-004,T-003",
            "--agent",
            "planner",
        ],
    );
    assert_eq!(out.status.code(), Some(1), "{}", stderr_text(&out));
    assert!(stderr_text(&out).contains("T-004"), "{}", stderr_text(&out));
}

#[test]
fn mark_verified_writes_the_line_without_running_the_check() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = wave_project(&tmp);

    // It never marks every task: --before or --only is needed, and a note.
    let out = todo(
        &home,
        &work,
        &[
            "verify",
            "--mark-verified",
            "--note",
            "old",
            "--agent",
            "planner",
        ],
    );
    assert_ne!(out.status.code(), Some(0), "{}", stderr_text(&out));
    let out = todo(
        &home,
        &work,
        &[
            "verify",
            "--mark-verified",
            "--before",
            "T-003",
            "--agent",
            "planner",
        ],
    );
    assert_ne!(out.status.code(), Some(0), "{}", stderr_text(&out));

    let before = read_text(&todo_file);
    let out = todo(
        &home,
        &work,
        &[
            "verify",
            "--mark-verified",
            "--before",
            "T-003",
            "--note",
            "finished before waves",
            "--dry-run",
            "--agent",
            "planner",
        ],
    );
    assert!(out.status.success(), "{}", stderr_text(&out));
    assert!(
        stdout_text(&out).contains("T-001, T-002"),
        "{}",
        stdout_text(&out)
    );
    assert_eq!(read_text(&todo_file), before);

    // T-001 and T-002 have a failing check; marking runs nothing, so they stay done.
    let out = todo(
        &home,
        &work,
        &[
            "verify",
            "--mark-verified",
            "--before",
            "T-003",
            "--note",
            "finished before waves",
            "--agent",
            "planner",
        ],
    );
    assert!(out.status.success(), "{}", stderr_text(&out));
    let text = read_text(&todo_file);
    assert_eq!(text.matches("- verified: ").count(), 2, "{text}");
    assert_eq!(
        text.matches("marked without running: finished before waves")
            .count(),
        2,
        "{text}"
    );
    assert!(!text.contains("blocked"), "{text}");

    // The wave now has only T-003 left (T-004 is claimed, so --only keeps it out of the way).
    let out = todo(
        &home,
        &work,
        &[
            "verify", "--wave", "--only", "T-003", "--agent", "planner", "--json",
        ],
    );
    assert!(out.status.success(), "{}", stderr_text(&out));
    assert_eq!(parse_json(&out.stdout)["data"]["checked"], 1);
}
