//! CLI tests for set --add-files (R-SCOPE-6, GitHub issue 15). Every fixture is invented and written
//! into a temporary folder.

// The helpers panic when a command or a file is wrong, which is how a test fails, as in the other
// test files (AGENTS.md "Test rules").
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use std::process::Output;

use chrono::Local;
use tempfile::TempDir;

use common::{parse_json, read_text, run_todo, setup_proj, stderr_text, stdout_text, write_toml};

const MARKER: &str = "<!-- TEST FIXTURE: invented data, not a real task list -->";

/// A todo.toml that names `src/lib.rs` as a shared file.
const SHARED_LIB: &str = "shared_files = [\"src/lib.rs\"]\n";

/// A claim time of now, written as `todo claim` writes it (R-IO-6): the claim is fresh.
fn fresh_claim() -> String {
    Local::now().format("%Y-%m-%dT%H:%M%:z").to_string()
}

/// One task block. `claimed` and `files` are written when given.
fn block(
    id: u32,
    title: &str,
    status: &str,
    owner: &str,
    claimed: Option<&str>,
    files: Option<&str>,
) -> String {
    // Every task has a level (R-LEVEL-1): these tests are about files, not levels.
    let mut text = format!(
        "### T-{id:03} · {title}\n- status: {status}\n- owner: {owner}\n- priority: P1 · difficulty: 2\n"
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

/// T-001 is claimed by alice with `files`; the project has no other task.
fn alice_owns(files: Option<&str>) -> String {
    let claimed = fresh_claim();
    body(&[block(
        1,
        "Registration",
        "claimed",
        "alice",
        Some(&claimed),
        files,
    )])
}

/// T-001 is claimed by alice with `src/a.rs`, and T-002 is claimed by bob with `src/lib.rs`.
fn alice_and_bob() -> String {
    let alice = fresh_claim();
    let bob = fresh_claim();
    body(&[
        block(
            1,
            "Registration",
            "claimed",
            "alice",
            Some(&alice),
            Some("src/a.rs"),
        ),
        block(
            2,
            "Shared module",
            "claimed",
            "bob",
            Some(&bob),
            Some("src/lib.rs"),
        ),
    ])
}

/// Runs `todo` with `args` in the project of `home` and `work`.
fn run(home: &std::path::Path, work: &std::path::Path, args: &[&str]) -> Output {
    run_todo(home, work, args, &[]).expect("run todo")
}

#[test]
fn the_owner_adds_a_file_with_a_note() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &alice_owns(Some("src/a.rs")));

    let out = run(
        &home,
        &work,
        &[
            "--agent",
            "alice",
            "set",
            "T-001",
            "--add-files",
            "src/lib.rs, src/a.rs",
            "--note",
            "registers the command",
        ],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let text = read_text(&todo_file);
    assert!(
        text.contains("- files: src/a.rs, src/lib.rs\n"),
        "the files line is wrong:\n{text}"
    );
    assert!(
        text.contains("files added: src/lib.rs \u{2014} registers the command"),
        "the note is missing:\n{text}"
    );
}

#[test]
fn adding_a_file_another_agent_holds_is_refused() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &alice_and_bob());
    let before = read_text(&todo_file);

    let out = run(
        &home,
        &work,
        &[
            "--json",
            "--agent",
            "alice",
            "set",
            "T-001",
            "--add-files",
            "src/lib.rs",
            "--note",
            "x",
        ],
    );
    assert_eq!(out.status.code(), Some(1), "stdout: {}", stdout_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "FILES_BUSY", "{json}");
    let message = json["error"]["message"].as_str().unwrap_or_default();
    assert!(
        message.contains("T-002 (claimed by bob)"),
        "the holder is not named: {message}"
    );
    // A refusal writes nothing.
    assert_eq!(read_text(&todo_file), before);
}

#[test]
fn force_adds_the_held_file_and_the_note_names_the_holder() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &alice_and_bob());

    let out = run(
        &home,
        &work,
        &[
            "--agent",
            "alice",
            "set",
            "T-001",
            "--add-files",
            "src/lib.rs",
            "--note",
            "x",
            "--force",
        ],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let text = read_text(&todo_file);
    assert!(
        text.contains("- files: src/a.rs, src/lib.rs\n"),
        "the files line is wrong:\n{text}"
    );
    assert!(
        text.contains("files added: src/lib.rs \u{2014} x (forced: files held by T-002)"),
        "the forced note is missing:\n{text}"
    );
}

#[test]
fn a_shared_file_another_agent_holds_can_be_added() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &alice_and_bob());
    write_toml(&work, SHARED_LIB);

    let out = run(
        &home,
        &work,
        &[
            "--agent",
            "alice",
            "set",
            "T-001",
            "--add-files",
            "src/lib.rs",
            "--note",
            "x",
        ],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    assert!(read_text(&todo_file).contains("- files: src/a.rs, src/lib.rs\n"));
}

#[test]
fn add_files_needs_a_note_and_cannot_go_with_files() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &alice_owns(Some("src/a.rs")));
    let before = read_text(&todo_file);

    let without_note = run(
        &home,
        &work,
        &[
            "--agent",
            "alice",
            "set",
            "T-001",
            "--add-files",
            "src/lib.rs",
        ],
    );
    assert_eq!(
        without_note.status.code(),
        Some(2),
        "{}",
        stderr_text(&without_note)
    );

    let with_files = run(
        &home,
        &work,
        &[
            "--agent",
            "alice",
            "set",
            "T-001",
            "--add-files",
            "src/lib.rs",
            "--note",
            "x",
            "--files",
            "src/x.rs",
        ],
    );
    assert_eq!(
        with_files.status.code(),
        Some(2),
        "{}",
        stderr_text(&with_files)
    );

    // Neither refusal writes anything.
    assert_eq!(read_text(&todo_file), before);
}

#[test]
fn add_files_refuses_unset_files_and_an_empty_note() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &alice_owns(Some("src/a.rs")));
    let before = read_text(&todo_file);

    let unset = run(
        &home,
        &work,
        &[
            "--agent",
            "alice",
            "set",
            "T-001",
            "--add-files",
            "src/lib.rs",
            "--note",
            "x",
            "--unset",
            "files",
        ],
    );
    assert_eq!(unset.status.code(), Some(2), "{}", stderr_text(&unset));

    let empty = run(
        &home,
        &work,
        &[
            "--agent",
            "alice",
            "set",
            "T-001",
            "--add-files",
            "src/lib.rs",
            "--note",
            "   ",
        ],
    );
    assert_eq!(empty.status.code(), Some(2), "{}", stderr_text(&empty));
    assert_eq!(read_text(&todo_file), before);
}

#[test]
fn adding_only_listed_files_writes_the_note() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &alice_owns(Some("src/a.rs")));

    let out = run(
        &home,
        &work,
        &[
            "--agent",
            "alice",
            "set",
            "T-001",
            "--add-files",
            "src/a.rs",
            "--note",
            "x",
        ],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let text = read_text(&todo_file);
    assert!(
        text.contains("- files: src/a.rs\n"),
        "the files line changed:\n{text}"
    );
    assert!(
        text.lines().any(|line| line.starts_with("- note (")
            && line.contains(", alice): ")
            && line.ends_with("files already listed: src/a.rs \u{2014} x")),
        "the note of alice is missing:\n{text}"
    );
}

#[test]
fn the_other_changes_are_written_when_the_files_are_listed() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &alice_owns(Some("src/a.rs")));

    let out = run(
        &home,
        &work,
        &[
            "--agent",
            "alice",
            "set",
            "T-001",
            "--add-files",
            "src/a.rs",
            "--note",
            "x",
            "--priority",
            "P0",
        ],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let text = read_text(&todo_file);
    assert!(
        text.contains("priority: P0"),
        "the priority is not written:\n{text}"
    );
    assert!(
        !text.contains("priority: P1"),
        "the old priority is still there:\n{text}"
    );
    assert!(
        text.contains("files already listed: src/a.rs \u{2014} x"),
        "the note is missing:\n{text}"
    );
}

#[test]
fn json_has_the_task_when_the_files_are_listed() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, &alice_owns(Some("src/a.rs")));

    let out = run(
        &home,
        &work,
        &[
            "--json",
            "--agent",
            "alice",
            "set",
            "T-001",
            "--add-files",
            "src/a.rs",
            "--note",
            "x",
        ],
    );
    assert!(out.status.success(), "stdout: {}", stdout_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["data"]["id"], "T-001", "{json}");
}

#[test]
fn add_files_without_an_entry_is_a_usage_error() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &alice_owns(Some("src/a.rs")));
    let before = read_text(&todo_file);

    let out = run(
        &home,
        &work,
        &[
            "--agent",
            "alice",
            "set",
            "T-001",
            "--add-files",
            " , ",
            "--note",
            "x",
        ],
    );
    assert_eq!(out.status.code(), Some(2), "{}", stderr_text(&out));
    assert_eq!(read_text(&todo_file), before);
}

#[test]
fn a_task_without_files_gets_the_entries() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &alice_owns(None));

    let out = run(
        &home,
        &work,
        &[
            "--agent",
            "alice",
            "set",
            "T-001",
            "--add-files",
            "src/lib.rs",
            "--note",
            "x",
        ],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    assert!(
        read_text(&todo_file).contains("- files: src/lib.rs\n"),
        "the files line is missing"
    );
}
