//! CLI tests for shared_files in todo.toml (R-SCOPE-5, GitHub issue 15). Every fixture is invented and
//! written into a temporary folder.

// The helpers panic when a command or a file is wrong, which is how a test fails, as in the other
// test files (AGENTS.md "Test rules").
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use std::process::Output;

use chrono::Local;
use tempfile::TempDir;

use common::{parse_json, read_text, run_todo, setup_proj, stderr_text, stdout_text, write_toml};
use todo::doc::{Document, Status};

const MARKER: &str = "<!-- TEST FIXTURE: invented data, not a real task list -->";

/// A todo.toml that names `src/lib.rs` as a shared file.
const SHARED_LIB: &str = "shared_files = [\"src/lib.rs\"]\n";

/// A claim time of now, written as `todo claim` writes it (R-IO-6): the claim is fresh.
fn fresh_claim() -> String {
    Local::now().format("%Y-%m-%dT%H:%M%:z").to_string()
}

/// One task block. `owner` is `—` for an open task. `claimed` and `files` are written when given.
fn block(
    id: u32,
    title: &str,
    status: &str,
    owner: &str,
    priority: &str,
    claimed: Option<&str>,
    files: Option<&str>,
) -> String {
    // Every task has a level (R-LEVEL-1): `next` hands out only leveled tasks, and these tests are
    // about files, not levels.
    let mut text = format!(
        "### T-{id:03} · {title}\n- status: {status}\n- owner: {owner}\n- priority: {priority} · difficulty: 2\n"
    );
    if let Some(claimed) = claimed {
        text.push_str(&format!("- claimed: {claimed}\n"));
    }
    if let Some(files) = files {
        text.push_str(&format!("- files: {files}\n"));
    }
    text.push('\n');
    text
}

/// A TODO.md with the marker, one section and the given task blocks.
fn body(blocks: &[String]) -> String {
    format!("{MARKER}\n## Queue\n\n{}", blocks.concat())
}

/// T-001 is claimed by alice with `src/lib.rs, src/a.rs`; T-002 is open with `second_files`.
fn claimed_and_open(second_files: &str) -> String {
    let claimed = fresh_claim();
    body(&[
        block(
            1,
            "Registration of alice",
            "claimed",
            "alice",
            "P1",
            Some(&claimed),
            Some("src/lib.rs, src/a.rs"),
        ),
        block(
            2,
            "Registration of bob",
            "open",
            "—",
            "P1",
            None,
            Some(second_files),
        ),
    ])
}

/// Runs `todo` with `args` in the project of `home` and `work`.
fn run(home: &std::path::Path, work: &std::path::Path, args: &[&str]) -> Output {
    run_todo(home, work, args, &[]).expect("run todo")
}

#[test]
fn a_claim_that_overlaps_only_on_shared_files_succeeds_with_a_note() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &claimed_and_open("src/lib.rs, src/b.rs"));
    write_toml(&work, SHARED_LIB);

    let out = run(&home, &work, &["--agent", "bob", "claim", "T-002"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let text = read_text(&todo_file);
    assert!(
        text.contains("claimed beside T-001 (shared files)"),
        "the note is missing:\n{text}"
    );
    let doc = Document::parse_bytes(text.as_bytes()).unwrap();
    let t2 = doc
        .tasks
        .iter()
        .find(|t| t.title == "Registration of bob")
        .unwrap();
    assert_eq!(t2.status, Status::Claimed);
    assert_eq!(t2.owner.as_deref(), Some("bob"));
}

#[test]
fn a_real_overlap_is_still_refused() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &claimed_and_open("src/lib.rs, src/a.rs"));
    write_toml(&work, SHARED_LIB);
    let before = read_text(&todo_file);

    // src/a.rs is not a shared file, so alice's T-001 still holds it.
    let out = run(
        &home,
        &work,
        &["--json", "--agent", "bob", "claim", "T-002"],
    );
    assert_eq!(out.status.code(), Some(1), "stdout: {}", stdout_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "FILES_BUSY", "{json}");
    assert_eq!(json["error"]["files_busy"][0], "T-001", "{json}");
    // A refusal writes nothing.
    assert_eq!(read_text(&todo_file), before);
}

#[test]
fn without_shared_files_the_claim_is_refused_as_before() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &claimed_and_open("src/lib.rs, src/b.rs"));
    let before = read_text(&todo_file);

    // No todo.toml: src/lib.rs is an ordinary file, held by alice's T-001.
    let out = run(
        &home,
        &work,
        &["--json", "--agent", "bob", "claim", "T-002"],
    );
    assert_eq!(out.status.code(), Some(1), "stdout: {}", stdout_text(&out));
    assert_eq!(parse_json(&out.stdout)["error"]["code"], "FILES_BUSY");
    assert_eq!(read_text(&todo_file), before);
}

#[test]
fn next_hands_out_a_task_that_shares_only_shared_files() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &claimed_and_open("src/lib.rs, src/b.rs"));
    write_toml(&work, SHARED_LIB);

    let out = run(
        &home,
        &work,
        &["--json", "--agent", "bob", "next", "--claim"],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    assert_eq!(parse_json(&out.stdout)["data"]["task"]["id"], "T-002");
    let doc = Document::parse_bytes(read_text(&todo_file).as_bytes()).unwrap();
    let t2 = doc
        .tasks
        .iter()
        .find(|t| t.title == "Registration of bob")
        .unwrap();
    assert_eq!(t2.status, Status::Claimed);
    assert_eq!(t2.owner.as_deref(), Some("bob"));
}

#[test]
fn waves_puts_tasks_that_share_only_shared_files_in_separate_lanes() {
    let tmp = TempDir::new().unwrap();
    // Both tasks are open and have no dependency, so both are in wave 1.
    let (home, work, _todo) = setup_proj(
        &tmp,
        &body(&[
            block(
                1,
                "Registration of alice",
                "open",
                "—",
                "P1",
                None,
                Some("src/lib.rs, src/a.rs"),
            ),
            block(
                2,
                "Registration of bob",
                "open",
                "—",
                "P1",
                None,
                Some("src/lib.rs, src/b.rs"),
            ),
        ]),
    );

    // Without todo.toml the shared file joins the two tasks into one lane.
    let without = run(&home, &work, &["waves"]);
    assert!(
        without.status.success(),
        "stderr: {}",
        stderr_text(&without)
    );
    let text = stdout_text(&without);
    assert!(text.contains("wave 1: 2 tasks in 1 lane"), "{text}");

    write_toml(&work, SHARED_LIB);
    let with = run(&home, &work, &["waves"]);
    assert!(with.status.success(), "stderr: {}", stderr_text(&with));
    let text = stdout_text(&with);
    assert!(text.contains("wave 1: 2 tasks in 2 lanes"), "{text}");
}
