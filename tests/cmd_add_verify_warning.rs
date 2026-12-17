//! CLI tests for the warning about a `verify` line from `add`, for one task and for `add --from`
//! (R-CHECK-1; GitHub issue 13), and for the `--verify` help naming the shell. A warning never
//! changes an exit code, and the line stays written.

mod common;

use std::io::Write;
use std::path::Path;
use std::process::{Output, Stdio};

use tempfile::TempDir;

use common::{
    FIXTURE_MARKER, clean_todo_command, read_text, run_todo, setup_proj, stderr_text, stdout_text,
};

const NOW: &str = "2026-11-15T12:00:00+01:00";

/// A task list with one section and no tasks, so the first added task is `T-001`.
fn empty_body() -> String {
    format!("{FIXTURE_MARKER}<!-- todo-format: 3 -->\n## Queue\n\n")
}

/// Runs `todo` with `args` and `input` on standard input, in a clean environment.
fn run_with_input(home: &Path, work: &Path, args: &[&str], input: &str) -> Output {
    let mut child = clean_todo_command(home, work)
        .args(args)
        .env("TODO_TEST_NOW", NOW)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn todo");
    child
        .stdin
        .as_mut()
        .expect("todo stdin")
        .write_all(input.as_bytes())
        .expect("write todo stdin");
    child.wait_with_output().expect("wait for todo")
}

#[test]
fn add_verify_warns_about_a_missing_script_and_suggests_todo_verify() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &empty_body());
    let out = run_todo(
        &home,
        &work,
        &[
            "add",
            "--title",
            "Check the script",
            "--priority",
            "P1",
            "--difficulty",
            "1",
            "--verify",
            "node check from the last step",
            "--agent",
            "alice",
        ],
        &[("TODO_TEST_NOW", NOW)],
    )
    .expect("run todo");
    assert!(out.status.success(), "{}", stderr_text(&out));
    assert!(read_text(&todo_file).contains("- verify: node check from the last step"));
    assert!(
        stderr_text(&out).contains("T-001: verify: node runs the script check"),
        "{}",
        stderr_text(&out)
    );
    assert!(
        stderr_text(&out).contains("try it now: todo verify T-001"),
        "{}",
        stderr_text(&out)
    );
}

#[test]
fn add_from_warns_only_for_the_task_with_a_verify_line() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &empty_body());
    let input = concat!(
        r#"{"title":"Plain task","priority":"P1","difficulty":"1"}"#,
        "\n",
        r#"{"title":"Checked task","priority":"P1","difficulty":"1","verify":"node check from the last step"}"#,
        "\n",
    );
    let out = run_with_input(
        &home,
        &work,
        &["add", "--from", "-", "--agent", "alice"],
        input,
    );
    assert!(out.status.success(), "{}", stderr_text(&out));
    assert!(read_text(&todo_file).contains("- verify: node check from the last step"));
    let stderr = stderr_text(&out);
    assert!(
        stderr.contains("T-002: verify: node runs the script check"),
        "{stderr}"
    );
    assert!(stderr.contains("try it now: todo verify T-002"), "{stderr}");
    assert!(!stderr.contains("T-001: verify"), "{stderr}");
    assert!(
        !stderr.contains("try it now: todo verify T-001"),
        "{stderr}"
    );
}

#[test]
fn add_without_verify_prints_no_verify_warning() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, &empty_body());
    let out = run_todo(
        &home,
        &work,
        &[
            "add",
            "--title",
            "Plain task",
            "--priority",
            "P1",
            "--difficulty",
            "1",
            "--agent",
            "alice",
        ],
        &[("TODO_TEST_NOW", NOW)],
    )
    .expect("run todo");
    assert!(out.status.success(), "{}", stderr_text(&out));
    assert!(
        !stderr_text(&out).contains("verify"),
        "{}",
        stderr_text(&out)
    );
    assert!(
        !stderr_text(&out).contains("try it now"),
        "{}",
        stderr_text(&out)
    );
}

#[test]
fn add_verify_help_names_the_shell() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, &empty_body());
    let out = clean_todo_command(&home, &work)
        .args(["add", "--help"])
        .output()
        .expect("run todo");
    assert!(out.status.success(), "{}", stderr_text(&out));
    // Help text wraps at the terminal width, so compare the words, not the line breaks.
    let help = stdout_text(&out)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        help.contains("PowerShell 7 (`pwsh`), else Windows PowerShell"),
        "{help}"
    );
    assert!(help.contains("`verify_shell`"), "{help}");
}
