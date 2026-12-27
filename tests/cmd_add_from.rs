//! CLI tests for input from files and standard input: `todo add --from`, `-` and `@path` (T-032,
//! T-034; R-WRITE-12, R-WRITE-13).

mod common;

use common::{parse_json, read_text, run_with_stdin, stderr_text};
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::process::Stdio;
use tempfile::TempDir;

#[test]
fn add_from_adds_30_tasks_with_at_refs_in_one_step() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("TODO.md");
    fs::write(&path, "<!-- todo-format: 1 -->\n\n## Tasks\n\n## Later\n").unwrap();

    let mut lines = Vec::new();
    for i in 1..=30 {
        if i == 1 {
            lines.push(
                r#"{"ref":"step1","title":"Task 1","priority":"P0","difficulty":"3","section":"Tasks"}"#.to_string(),
            );
        } else if i == 30 {
            lines.push(
                r#"{"title":"Task 30","priority":"P2","difficulty":"3","section":"Later","depends":["@step1","@step29"]}"#
                    .to_string(),
            );
        } else {
            let prev = i - 1;
            lines.push(format!(
                r#"{{"ref":"step{i}","title":"Task {i}","priority":"P1","difficulty":"3","section":"Tasks","depends":"@step{prev}"}}"#
            ));
        }
    }
    let payload = lines.join("\n");

    let mut child = common::todo_bin()
        .current_dir(dir.path())
        .args(["--json", "--agent", "coordinator", "add", "--from", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(payload.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_text(&out));

    let json: Value = parse_json(&out.stdout);
    assert_eq!(json["data"]["count"], 30);
    assert_eq!(json["data"]["ids"][0], "T-001");
    assert_eq!(json["data"]["ids"][29], "T-030");

    let task30 = &json["data"]["added"][29];
    assert_eq!(task30["section"], "Later");
    assert_eq!(task30["dependencies"][0]["id"], "T-001");
    assert_eq!(task30["dependencies"][1]["id"], "T-029");
}

#[test]
fn add_from_rejects_whole_batch_on_one_bad_entry() {
    let dir = TempDir::new().unwrap();
    let path = dir.path().join("TODO.md");
    let initial = "<!-- todo-format: 1 -->\n\n## Tasks\n";
    fs::write(&path, initial).unwrap();

    // Entry 2 has an unknown @ref -> whole batch must fail and TODO.md must stay unchanged.
    let batch_file = dir.path().join("batch.jsonl");
    fs::write(
        &batch_file,
        "{\"ref\":\"a\",\"title\":\"Good task\",\"priority\":\"P1\",\"difficulty\":\"3\"}\n\
         {\"title\":\"Bad ref task\",\"priority\":\"P1\",\"difficulty\":\"3\",\"depends\":\"@missing\"}\n",
    )
    .unwrap();

    let out = common::assert_todo_bin()
        .current_dir(dir.path())
        .args([
            "--json",
            "--agent",
            "coordinator",
            "add",
            "--from",
            batch_file.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(read_text(&path), initial);

    // Next real `add` still gets T-001 (ids.json was not bumped).
    let next_add = common::assert_todo_bin()
        .current_dir(dir.path())
        .args([
            "--json",
            "--agent",
            "coordinator",
            "add",
            "--title",
            "First real task",
            "--priority",
            "P1",
            "--difficulty",
            "3",
        ])
        .output()
        .unwrap();
    assert_eq!(next_add.status.code(), Some(0));
    let next_json: Value = parse_json(&next_add.stdout);
    assert_eq!(next_json["data"]["id"], "T-001");
}

// Tests for `-` (stdin) and `@path` text options (T-032; R-WRITE-12).

const TRICKY: &str = r#"Keep "double", 'single', `backticks`, and $env:VAR $(sub) intact!"#;

#[test]
fn text_with_quotes_backticks_and_dollar_arrives_intact_via_stdin_and_at_file() {
    let dir = TempDir::new().unwrap();
    fs::write(
        dir.path().join("TODO.md"),
        "<!-- todo-format: 1 -->\n\n## Tasks\n\n### T-001 · Initial\n- status: open\n- owner: —\n- priority: P1\n",
    )
    .unwrap();

    // 1. `note` reading from stdin (`-`).
    let note_out = run_with_stdin(
        dir.path(),
        &["--json", "--agent", "alice", "note", "T-001", "-"],
        TRICKY,
    );
    assert_eq!(note_out.status.code(), Some(0));
    let note_json: Value = parse_json(&note_out.stdout);
    assert_eq!(note_json["data"]["notes"][0]["text"], TRICKY);

    // 2. `add` reading `--title` from `@path` (with spaces and non-ASCII in path).
    let sub = dir.path().join("my notes café");
    fs::create_dir_all(&sub).unwrap();
    let msg_file = sub.join("title.txt");
    fs::write(&msg_file, format!("\u{feff}{TRICKY}\n")).unwrap();
    let at_arg = format!("@{}", msg_file.display());

    let add_out = common::assert_todo_bin()
        .current_dir(dir.path())
        .args([
            "--json",
            "--agent",
            "alice",
            "add",
            "--title",
            &at_arg,
            "--priority",
            "P1",
            "--difficulty",
            "3",
            "--problem",
            &at_arg,
        ])
        .output()
        .unwrap();
    assert_eq!(
        add_out.status.code(),
        Some(0),
        "stderr: {}",
        stderr_text(&add_out)
    );
    let add_json: Value = parse_json(&add_out.stdout);
    assert_eq!(add_json["data"]["title"], TRICKY);
    assert_eq!(add_json["data"]["problem"], TRICKY);

    // 3. `done --note -` from stdin.
    let done_out = run_with_stdin(
        dir.path(),
        &["--json", "--agent", "alice", "done", "T-001", "--note", "-"],
        TRICKY,
    );
    assert_eq!(done_out.status.code(), Some(0));
    let done_json: Value = parse_json(&done_out.stdout);
    let notes = done_json["data"]["notes"].as_array().unwrap();
    assert!(
        notes
            .iter()
            .any(|n| n["text"].as_str().unwrap().contains(TRICKY))
    );

    // 4. Missing `@path` returns exit 4 (`NO_FILE`).
    let missing = common::assert_todo_bin()
        .current_dir(dir.path())
        .args(["--agent", "alice", "note", "T-002", "@does-not-exist.txt"])
        .output()
        .unwrap();
    assert_eq!(missing.status.code(), Some(4));
}
