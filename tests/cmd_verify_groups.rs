//! CLI tests for verify --wave and --retry-given-back running each distinct command once (R-VERIFY-9,
//! GitHub issue 16).
//!
//! The checks are tiny invented commands. A counting check appends one line to `runs.txt` in the
//! project folder each time it runs, so a test can count the runs. Each runs on the default shell of
//! the platform, so the same test passes on Windows and Linux.

mod common;

use std::path::Path;
use std::process::Output;

use tempfile::TempDir;

use common::{parse_json, read_text, run_todo, setup_proj, stderr_text, stdout_text, write_toml};

/// The clock of every command in these tests (the `TODO_TEST_NOW` hook), so note dates are fixed.
const NOW: &str = "2026-11-15T12:00:00+01:00";

/// Runs `todo` in `work` at the test clock.
fn todo(home: &Path, work: &Path, args: &[&str]) -> Output {
    run_todo(home, work, args, &[("TODO_TEST_NOW", NOW)]).unwrap()
}

/// A check that passes on this platform's default shell.
fn pass_check() -> &'static str {
    "exit 0"
}

/// A check that prints `message` and fails with exit code 1.
fn fail_check(message: &str) -> String {
    if cfg!(windows) {
        format!("Write-Output \"{message}\"; exit 1")
    } else {
        format!("echo \"{message}\"; exit 1")
    }
}

/// A check that appends one line to `runs.txt` in its folder and passes.
fn counting_check() -> &'static str {
    if cfg!(windows) {
        "Add-Content -Path runs.txt -Value x; exit 0"
    } else {
        "echo x >> runs.txt; exit 0"
    }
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
    let mut text =
        "<!-- TEST FIXTURE: invented data, not a real task list -->\n# Fixture\n\n## Now\n\n"
            .to_string();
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

/// The number of lines in `runs.txt` in the project folder: one per run of the counting check.
fn runs_of(work: &Path) -> usize {
    read_text(&work.join("runs.txt")).lines().count()
}

#[test]
fn one_command_shared_by_two_tasks_runs_once_and_both_are_verified() {
    let tmp = TempDir::new().unwrap();
    let body = file(&[
        done_task("T-001", counting_check()),
        // The reader trims the field value, so this task shares the command too.
        done_task("T-002", &format!("{} ", counting_check())),
        done_task("T-003", pass_check()),
    ]);
    let (home, work, todo_file) = setup_proj(&tmp, &body);
    write_toml(&work, "verify_when = \"wave\"\n");

    let out = todo(&home, &work, &["verify", "--wave", "--agent", "planner"]);
    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout: {}; stderr: {}",
        stdout_text(&out),
        stderr_text(&out)
    );
    assert_eq!(runs_of(&work), 1, "the shared command runs once");
    let text = read_text(&todo_file);
    assert_eq!(text.matches("- verified:").count(), 3, "{text}");
    let shown = stdout_text(&out);
    assert!(shown.contains("T-001, T-002: passed in "), "{shown}");
    assert!(shown.contains("T-003: passed in "), "{shown}");
    assert!(
        shown.contains("checked 3 done task(s) with 2 command(s)"),
        "{shown}"
    );
}

#[test]
fn a_failing_shared_command_gives_every_task_of_the_group_back() {
    let tmp = TempDir::new().unwrap();
    let broken = fail_check("broken");
    let body = file(&[done_task("T-001", &broken), done_task("T-002", &broken)]);
    let (home, work, todo_file) = setup_proj(&tmp, &body);
    write_toml(&work, "verify_when = \"wave\"\n");

    let out = todo(&home, &work, &["verify", "--wave", "--agent", "planner"]);
    assert_eq!(out.status.code(), Some(1), "stderr: {}", stderr_text(&out));
    let shown = stdout_text(&out);
    assert!(shown.contains("T-001, T-002: failed in "), "{shown}");
    assert!(
        shown.contains("given back (blocked, as stuck): T-001, T-002"),
        "{shown}"
    );
    let text = read_text(&todo_file);
    assert_eq!(text.matches("- status: blocked").count(), 2, "{text}");

    // The same wave as JSON, on a fresh copy of the fixture: both failures are listed, and each log
    // holds the output of the one run.
    let tmp_again = TempDir::new().unwrap();
    let (home_again, work_again, _todo_file_again) = setup_proj(&tmp_again, &body);
    write_toml(&work_again, "verify_when = \"wave\"\n");
    let out = todo(
        &home_again,
        &work_again,
        &["--json", "verify", "--wave", "--agent", "planner"],
    );
    assert_eq!(out.status.code(), Some(1), "stderr: {}", stderr_text(&out));
    let json = parse_json(&out.stdout);
    let failed = json["data"]["failed"].as_array().unwrap();
    assert_eq!(failed.len(), 2, "{json}");
    assert_eq!(failed[0]["task"], "T-001", "{json}");
    assert_eq!(failed[1]["task"], "T-002", "{json}");
    let first = read_text(Path::new(failed[0]["log"].as_str().unwrap()));
    let second = read_text(Path::new(failed[1]["log"].as_str().unwrap()));
    assert!(first.contains("broken"), "{first}");
    assert_eq!(first, second);
}

#[test]
fn json_runs_list_each_command_once_with_its_tasks() {
    let tmp = TempDir::new().unwrap();
    let body = file(&[
        done_task("T-001", pass_check()),
        done_task("T-002", pass_check()),
        done_task("T-003", &fail_check("bad")),
    ]);
    let (home, work, _todo_file) = setup_proj(&tmp, &body);
    write_toml(&work, "verify_when = \"wave\"\n");

    let out = todo(
        &home,
        &work,
        &["--json", "verify", "--wave", "--agent", "planner"],
    );
    assert_eq!(out.status.code(), Some(1), "stderr: {}", stderr_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["data"]["checked"], 3, "{json}");
    let runs = json["data"]["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 2, "{json}");
    assert_eq!(runs[0]["tasks"], serde_json::json!(["T-001", "T-002"]));
    assert_eq!(runs[0]["passed"], true, "{json}");
    assert_eq!(runs[0]["command"], "exit 0", "{json}");
    assert!(runs[0]["seconds"].is_number(), "{json}");
    assert_eq!(runs[1]["tasks"], serde_json::json!(["T-003"]));
    assert_eq!(runs[1]["passed"], false, "{json}");
    assert_eq!(json["data"]["failed"][0]["task"], "T-003", "{json}");
}

#[test]
fn retry_given_back_runs_a_shared_command_once() {
    let tmp = TempDir::new().unwrap();
    let counting = format!("verify: {}", counting_check());
    // Two tasks that a failed check gave back: blocked, no owner, a commit, and the stuck note.
    let given_back = |id: &str| {
        block(
            id,
            "Given back",
            &[
                "status: blocked",
                "priority: P1 · difficulty: 2",
                "commit: 0123456789abcdef0123456789abcdef01234567",
                &counting,
                "note (2026-11-15, alice): added",
                "note (2026-11-15, planner): stuck — verify failed after done: x",
            ],
        )
    };
    let body = file(&[given_back("T-001"), given_back("T-002")]);
    let (home, work, todo_file) = setup_proj(&tmp, &body);
    write_toml(&work, "verify_when = \"wave\"\n");

    let out = todo(
        &home,
        &work,
        &["verify", "--retry-given-back", "--agent", "planner"],
    );
    assert_eq!(
        out.status.code(),
        Some(0),
        "stdout: {}; stderr: {}",
        stdout_text(&out),
        stderr_text(&out)
    );
    assert_eq!(runs_of(&work), 1, "the shared command runs once");
    let shown = stdout_text(&out);
    assert!(
        shown.contains("checked 2 given-back task(s) with 1 command(s)"),
        "{shown}"
    );
    assert!(
        shown.contains("passed, done again: T-001, T-002"),
        "{shown}"
    );
    let text = read_text(&todo_file);
    assert_eq!(text.matches("- status: done").count(), 2, "{text}");
    assert_eq!(text.matches("- owner: planner").count(), 2, "{text}");
}
