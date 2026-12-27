//! CLI tests for finding tasks by their text: `todo search` and titles as task arguments (T-029,
//! T-046; R-READ-6, R-ID-4).

mod common;

use common::parse_json;
use serde_json::Value;
use std::fs;
use tempfile::TempDir;

#[test]
fn search_finds_text_in_titles_fields_and_notes_and_archive() {
    let dir = TempDir::new().unwrap();
    let home = dir.path().join("home");
    let work = dir.path().join("work");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&work).unwrap();

    fs::write(
        work.join("TODO.md"),
        "<!-- TEST FIXTURE: invented data, not a real task list -->\n\
         <!-- todo-format: 1 -->\n\n\
         ## Tasks\n\n\
         ### T-001 · Alpha parser fix\n\
         - status: open\n\
         - priority: P1\n\
         - files: src/lexer.rs\n\
         - note (2026-11-15, alice): checked tokenizer\n\n\
         ### T-002 · Beta task\n\
         - status: blocked\n\
         - priority: P2\n\
         - problem: fails on UTF-8 BOM\n\
         - note (2026-11-15, bob): blocked — waiting on parser team\n",
    )
    .unwrap();

    fs::write(
        work.join("TODO-archive.md"),
        "<!-- TEST FIXTURE: invented data, not a real task list -->\n\
         <!-- todo-format: 1 -->\n\n\
         ## Tasks\n\n\
         ### T-099 · Archived parser work\n\
         - status: done\n\
         - priority: P1\n\
         - owner: alice\n\
         - note (2026-11-14, alice): done — shipped\n",
    )
    .unwrap();

    // Search in TODO.md: matches title of T-001 and note of T-002.
    let out = common::assert_todo_bin()
        .current_dir(&work)
        .env("HOME", &home)
        .env("APPDATA", &home)
        .args(["search", "PARSER"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).unwrap();
    assert!(stdout.contains("T-001"), "{stdout}");
    assert!(stdout.contains("T-002"), "{stdout}");
    assert!(!stdout.contains("T-099"), "{stdout}");
    assert!(stdout.contains("2 matches in 2 tasks"), "{stdout}");

    // Search in field value.
    let field_out = common::assert_todo_bin()
        .current_dir(&work)
        .env("HOME", &home)
        .env("APPDATA", &home)
        .args(["--json", "search", "UTF-8 BOM"])
        .output()
        .unwrap();
    assert!(field_out.status.success());
    let json: Value = parse_json(&field_out.stdout);
    assert_eq!(json["schema"], "todo.search.v1");
    assert_eq!(json["data"]["count"], 1);
    assert_eq!(json["data"]["matches"][0]["id"], "T-002");
    assert_eq!(json["data"]["matches"][0]["field"], "problem");

    // Search in archive.
    let arch_out = common::assert_todo_bin()
        .current_dir(&work)
        .env("HOME", &home)
        .env("APPDATA", &home)
        .args(["--json", "search", "parser", "--archive"])
        .output()
        .unwrap();
    assert!(arch_out.status.success());
    let arch_json: Value = parse_json(&arch_out.stdout);
    assert_eq!(arch_json["data"]["archive"], true);
    assert_eq!(arch_json["data"]["count"], 1);
    assert_eq!(arch_json["data"]["matches"][0]["id"], "T-099");
}

// Tests for title matching on task arguments (T-029; R-ID-4).

const FIXTURE: &str = "\
<!-- todo-format: 1 -->

## Tasks

### T-001 · Fix login timeout
- status: open
- owner: —
- priority: P1

### T-002 · Fix signup timeout
- status: claimed
- owner: bob
- priority: P2

### T-003 · Fix old login bug
- status: done
- owner: alice
- priority: P2

### T-004 · Dropped login experiment
- status: dropped
- owner: —
- priority: P3
";

#[test]
fn title_matching_unique_ambiguous_none_and_skips_done_dropped() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("TODO.md"), FIXTURE).unwrap();

    // Unique match ignoring case ("LOGIN" matches only T-001 because T-003 is done and T-004 is dropped).
    let show_out = common::assert_todo_bin()
        .current_dir(dir.path())
        .args(["--json", "show", "LOGIN"])
        .output()
        .unwrap();
    assert_eq!(show_out.status.code(), Some(0));
    let show_json: Value = parse_json(&show_out.stdout);
    assert_eq!(show_json["data"]["id"], "T-001");

    // Write command by title ("login timeout") claims T-001.
    let claim_out = common::assert_todo_bin()
        .current_dir(dir.path())
        .args(["--json", "--agent", "alice", "claim", "login timeout"])
        .output()
        .unwrap();
    assert_eq!(claim_out.status.code(), Some(0));
    let claim_json: Value = parse_json(&claim_out.stdout);
    assert_eq!(claim_json["data"]["id"], "T-001");
    assert_eq!(claim_json["data"]["status"], "claimed");

    // Ambiguous match ("timeout" matches T-001 and T-002) exits 1 and lists candidates.
    let ambig_out = common::assert_todo_bin()
        .current_dir(dir.path())
        .args(["--json", "show", "timeout"])
        .output()
        .unwrap();
    assert_eq!(ambig_out.status.code(), Some(1));
    let ambig_json: Value = parse_json(&ambig_out.stdout);
    assert_eq!(ambig_json["error"]["code"], "AMBIGUOUS");
    let candidates = ambig_json["error"]["candidates"].as_array().unwrap();
    assert_eq!(candidates.len(), 2);
    assert_eq!(candidates[0], "T-001");
    assert_eq!(candidates[1], "T-002");

    // Done/dropped-only title ("old login" / "experiment") is never matched.
    let done_only = common::assert_todo_bin()
        .current_dir(dir.path())
        .args(["show", "old login"])
        .output()
        .unwrap();
    assert_eq!(done_only.status.code(), Some(1));

    let dropped_only = common::assert_todo_bin()
        .current_dir(dir.path())
        .args(["--agent", "alice", "note", "experiment", "--text", "hi"])
        .output()
        .unwrap();
    assert_eq!(dropped_only.status.code(), Some(1));

    // No matches exits 1.
    let none_out = common::assert_todo_bin()
        .current_dir(dir.path())
        .args(["show", "nonexistent"])
        .output()
        .unwrap();
    assert_eq!(none_out.status.code(), Some(1));
}
