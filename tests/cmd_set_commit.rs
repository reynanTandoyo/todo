//! CLI tests for `todo set --commit`: correcting the commit of a done task (R-WRITE-4, R-SCOPE-2).

mod common;
#[path = "support/git.rs"]
mod git_support;

use std::fs;
use std::path::Path;

use tempfile::TempDir;

use common::{FIXTURE_MARKER, git, read_text, run_todo, setup_proj, stderr_text};
use git_support::init;

const NOW: &str = "2026-11-15T14:30:00+01:00";

fn body(status: &str) -> String {
    format!(
        "{FIXTURE_MARKER}<!-- todo-format: 3 -->\n## Queue\n\n### T-001 · Fix the thing\n- status: {status}\n- owner: alice\n- priority: P1\n- difficulty: 2\n- files: src/a.rs\n- commit: 3b0ff82\n"
    )
}

fn write(dir: &Path, rel: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().expect("parent")).expect("folder");
    fs::write(path, "x\n").expect("file");
}

fn commit_all(dir: &Path, message: &str) {
    git(dir, &["add", "-A"]);
    git(
        dir,
        &[
            "-c",
            "user.name=x",
            "-c",
            "user.email=x@example.invalid",
            "commit",
            "-q",
            "-m",
            message,
        ],
    );
}

fn set_commit(home: &Path, work: &Path, value: &str, force: bool) -> std::process::Output {
    let mut args = vec!["set", "T-001", "--agent", "alice", "--commit", value];
    if force {
        args.push("--force");
    }
    run_todo(home, work, &args, &[("TODO_TEST_NOW", NOW)]).expect("run todo")
}

#[test]
fn set_commit_replaces_the_commit_after_the_checks_of_done() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &body("done"));
    init(&work);
    write(&work, "src/a.rs");
    commit_all(&work, "T-001: the real work");
    let real = git(&work, &["rev-parse", "HEAD"]);
    write(&work, "src/other.rs");
    commit_all(&work, "T-002: something else");
    let other = git(&work, &["rev-parse", "HEAD"]);

    // A commit that does not exist is refused, and nothing changes.
    let before = read_text(&todo_file);
    let out = set_commit(&home, &work, "deadbeef", false);
    assert_ne!(out.status.code(), Some(0), "{}", stderr_text(&out));
    assert_eq!(read_text(&todo_file), before);

    // A commit that changed a file outside the task's files is refused unless forced.
    let out = set_commit(&home, &work, &other, false);
    assert_eq!(out.status.code(), Some(1), "{}", stderr_text(&out));
    assert!(stderr_text(&out).contains("OUT_OF_SCOPE") || stderr_text(&out).contains("outside"));
    assert_eq!(read_text(&todo_file), before);

    // The right commit replaces the old value with its full hash.
    let out = set_commit(&home, &work, &real, false);
    assert!(out.status.success(), "{}", stderr_text(&out));
    let text = read_text(&todo_file);
    assert!(text.contains(&format!("- commit: {real}\n")), "{text}");
    assert!(!text.contains("3b0ff82"), "{text}");

    // `--force` allows a commit outside the files.
    let out = set_commit(&home, &work, &other, true);
    assert!(out.status.success(), "{}", stderr_text(&out));
    assert!(read_text(&todo_file).contains(&format!("- commit: {other}\n")));
}

#[test]
fn set_commit_is_for_done_tasks_only() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &body("claimed"));
    init(&work);
    write(&work, "src/a.rs");
    commit_all(&work, "T-001: work");
    let before = read_text(&todo_file);

    let out = set_commit(&home, &work, "HEAD", false);
    assert_eq!(out.status.code(), Some(1), "{}", stderr_text(&out));
    assert!(
        stderr_text(&out).contains("done task"),
        "{}",
        stderr_text(&out)
    );
    assert_eq!(read_text(&todo_file), before);
}

#[test]
fn set_commit_records_several_commits() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &body("done"));
    init(&work);
    write(&work, "src/a.rs");
    commit_all(&work, "T-001: the first part");
    let first = git(&work, &["rev-parse", "HEAD"]);
    fs::write(work.join("src/a.rs"), "y\n").expect("file");
    commit_all(&work, "T-001: the second part");
    let second = git(&work, &["rev-parse", "HEAD"]);

    // One `--commit` for each commit: both are recorded, in the order given.
    let args = [
        "set",
        "T-001",
        "--agent",
        "alice",
        "--commit",
        first.as_str(),
        "--commit",
        second.as_str(),
    ];
    let out = run_todo(&home, &work, &args, &[("TODO_TEST_NOW", NOW)]).expect("run todo");
    assert!(out.status.success(), "{}", stderr_text(&out));
    let text = read_text(&todo_file);
    assert!(
        text.contains(&format!("- commit: {first}, {second}\n")),
        "{text}"
    );
}

#[test]
fn set_commit_checks_the_files_of_every_commit() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &body("done"));
    init(&work);
    // The first commit changes a file outside the task's files; the second one is inside them.
    write(&work, "src/other.rs");
    commit_all(&work, "T-001: a file outside the task");
    let outside = git(&work, &["rev-parse", "HEAD"]);
    write(&work, "src/a.rs");
    commit_all(&work, "T-001: the work in the task's files");
    let inside = git(&work, &["rev-parse", "HEAD"]);

    let before = read_text(&todo_file);
    let args = [
        "set",
        "T-001",
        "--agent",
        "alice",
        "--commit",
        outside.as_str(),
        "--commit",
        inside.as_str(),
    ];
    let out = run_todo(&home, &work, &args, &[("TODO_TEST_NOW", NOW)]).expect("run todo");
    assert_eq!(out.status.code(), Some(1), "{}", stderr_text(&out));
    assert!(
        stderr_text(&out).contains("outside its files: src/other.rs"),
        "{}",
        stderr_text(&out)
    );
    assert_eq!(read_text(&todo_file), before);
}
