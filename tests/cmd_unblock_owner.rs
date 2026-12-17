//! CLI tests for `todo unblock --owner`, `--open` and the `status:` line (T-312, GitHub issue 12;
//! R-WRITE-5, DEC-077): a task a failed check gave back goes straight to a named worker, `--open`
//! frees a blocked task, and the session follows the owner. Every fixture is invented and written
//! into a temporary folder.

// The helpers panic when a command or a file is wrong, which is how a test fails, as in the other
// test files (AGENTS.md "Test rules").
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use std::fs;
use std::path::Path;
use std::process::Output;

use chrono::Local;
use tempfile::TempDir;

use common::{parse_json, run_todo, setup_proj, stderr_text, stdout_text};

const MARKER: &str = "<!-- TEST FIXTURE: invented data, not a real task list -->";

/// A claim time of now, written as `todo claim` writes it (R-IO-6): the claim is fresh.
fn fresh_claim() -> String {
    Local::now().format("%Y-%m-%dT%H:%M%:z").to_string()
}

/// A TODO.md with the marker, one section and the given task block.
fn body(task: &str) -> String {
    format!("{MARKER}\n## Queue\n\n{task}")
}

/// T-001 as a failed check gives it back: blocked, no owner, and the note that says why.
fn given_back() -> String {
    "### T-001 · Parse the config\n\
- status: blocked\n\
- owner: —\n\
- priority: P1 · difficulty: 2\n\
- note (2026-12-01, w): stuck — x\n"
        .to_string()
}

/// T-001 blocked while alice holds it: the claim and its session are still written.
fn blocked_by_alice(claimed: &str) -> String {
    format!(
        "### T-001 · Parse the config\n\
- status: blocked\n\
- owner: alice\n\
- priority: P1 · difficulty: 2\n\
- claimed: {claimed}\n\
- session: s-alice\n"
    )
}

/// Runs `todo` with `args` in the project of `home` and `work`.
fn run(home: &Path, work: &Path, args: &[&str]) -> Output {
    run_todo(home, work, args, &[]).expect("run todo")
}

/// The lines of the task block `id`, from its heading up to the next heading.
fn task_lines(text: &str, id: &str) -> Vec<String> {
    let heading = format!("### {id} ");
    let mut lines = Vec::new();
    let mut inside = false;
    for line in text.lines().map(|l| l.trim_end_matches('\r')) {
        if line.starts_with('#') {
            inside = line.starts_with(&heading);
            continue;
        }
        if inside {
            lines.push(line.to_string());
        }
    }
    lines
}

/// Whether the task block holds a `- claimed:` line.
fn has_claim(lines: &[String]) -> bool {
    lines.iter().any(|l| l.starts_with("- claimed:"))
}

/// Whether the task block holds a `- session:` line.
fn has_session(lines: &[String]) -> bool {
    lines.iter().any(|l| l.starts_with("- session:"))
}

#[test]
fn owner_hands_a_given_back_task_to_the_named_worker_without_a_session() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &body(&given_back()));

    let out = run(
        &home,
        &work,
        &["--agent", "orch", "unblock", "T-001", "--owner", "worker-3"],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));

    let text = fs::read_to_string(&todo_file).unwrap();
    let t1 = task_lines(&text, "T-001");
    assert!(t1.iter().any(|l| l == "- status: claimed"), "{t1:?}");
    assert!(t1.iter().any(|l| l == "- owner: worker-3"), "{t1:?}");
    assert!(has_claim(&t1), "{t1:?}");
    assert!(!has_session(&t1), "{t1:?}");
    assert!(
        stdout_text(&out).contains("status: claimed by worker-3"),
        "{}",
        stdout_text(&out)
    );
}

#[test]
fn plain_unblock_of_a_given_back_task_says_it_is_open_and_has_no_owner() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &body(&given_back()));

    let out = run(&home, &work, &["--agent", "orch", "unblock", "T-001"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));

    let text = fs::read_to_string(&todo_file).unwrap();
    let t1 = task_lines(&text, "T-001");
    assert!(t1.iter().any(|l| l == "- status: open"), "{t1:?}");
    assert!(!has_claim(&t1), "{t1:?}");
    assert!(
        stdout_text(&out).contains("status: open (it had no owner"),
        "{}",
        stdout_text(&out)
    );
}

#[test]
fn unblock_by_another_agent_with_force_keeps_the_owner_and_the_owners_session() {
    let tmp = TempDir::new().unwrap();
    let claimed = fresh_claim();
    let (home, work, todo_file) = setup_proj(&tmp, &body(&blocked_by_alice(&claimed)));

    let out = run(
        &home,
        &work,
        &["--agent", "orch", "unblock", "T-001", "--force"],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));

    let text = fs::read_to_string(&todo_file).unwrap();
    let t1 = task_lines(&text, "T-001");
    assert!(t1.iter().any(|l| l == "- status: claimed"), "{t1:?}");
    assert!(t1.iter().any(|l| l == "- owner: alice"), "{t1:?}");
    assert!(t1.iter().any(|l| l == "- session: s-alice"), "{t1:?}");
    assert!(
        stdout_text(&out).contains("status: claimed by alice"),
        "{}",
        stdout_text(&out)
    );
}

#[test]
fn open_frees_a_blocked_task_and_removes_the_owner_the_claim_and_the_session() {
    let tmp = TempDir::new().unwrap();
    let claimed = fresh_claim();
    let (home, work, todo_file) = setup_proj(&tmp, &body(&blocked_by_alice(&claimed)));

    let out = run(
        &home,
        &work,
        &["--agent", "alice", "unblock", "T-001", "--open"],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));

    let text = fs::read_to_string(&todo_file).unwrap();
    let t1 = task_lines(&text, "T-001");
    assert!(t1.iter().any(|l| l == "- status: open"), "{t1:?}");
    assert!(t1.iter().any(|l| l == "- owner: —"), "{t1:?}");
    assert!(!has_claim(&t1), "{t1:?}");
    assert!(!has_session(&t1), "{t1:?}");
    assert!(
        stdout_text(&out).contains("status: open (--open)"),
        "{}",
        stdout_text(&out)
    );
}

#[test]
fn owner_and_open_cannot_be_combined() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &body(&given_back()));
    let before = fs::read(&todo_file).unwrap();

    let out = run(
        &home,
        &work,
        &[
            "--agent", "orch", "unblock", "T-001", "--owner", "a", "--open",
        ],
    );
    assert_eq!(out.status.code(), Some(2), "{}", stderr_text(&out));
    assert_eq!(fs::read(&todo_file).unwrap(), before);
}

#[test]
fn owner_of_a_task_another_agent_holds_needs_force() {
    let tmp = TempDir::new().unwrap();
    let claimed = fresh_claim();
    let (home, work, todo_file) = setup_proj(&tmp, &body(&blocked_by_alice(&claimed)));
    let before = fs::read(&todo_file).unwrap();

    let out = run(
        &home,
        &work,
        &[
            "--json", "--agent", "orch", "unblock", "T-001", "--owner", "bob",
        ],
    );
    assert_eq!(out.status.code(), Some(1), "{}", stdout_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "NOT_OWNER", "{json}");
    assert_eq!(fs::read(&todo_file).unwrap(), before);
}

#[test]
fn json_output_of_an_owner_unblock_is_the_claimed_task() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _todo_file) = setup_proj(&tmp, &body(&given_back()));

    let out = run(
        &home,
        &work,
        &[
            "--json", "--agent", "orch", "unblock", "T-001", "--owner", "worker-3",
        ],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["ok"], true, "{json}");
    assert_eq!(json["schema"], "todo.unblock.v1", "{json}");
    assert_eq!(json["data"]["status"], "claimed", "{json}");
    assert_eq!(json["data"]["owner"], "worker-3", "{json}");
}

#[test]
fn owner_naming_the_caller_writes_the_callers_session() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &body(&given_back()));

    let out = run(
        &home,
        &work,
        &[
            "--agent",
            "worker-3",
            "--session",
            "s-w3",
            "unblock",
            "T-001",
            "--owner",
            "worker-3",
        ],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));

    let text = fs::read_to_string(&todo_file).unwrap();
    let t1 = task_lines(&text, "T-001");
    assert!(t1.iter().any(|l| l == "- session: s-w3"), "{t1:?}");
}
