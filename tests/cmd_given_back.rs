//! CLI tests for tasks that `todo verify --wave` gave back: closing them again, the list filter and
//! the retry (R-VERIFY-2, R-VERIFY-5, R-WRITE-21; GitHub issue 4).

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use tempfile::TempDir;

use common::{
    FIXTURE_MARKER, git, parse_json, read_text, run_todo, setup_proj, stderr_text, stdout_text,
};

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
    git(&work, &["init", "-q"]);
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
