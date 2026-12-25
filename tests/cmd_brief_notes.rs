//! CLI tests for the notes in the work order of todo brief (R-DETAIL-3, GitHub issue 17). Every fixture is invented (TEST-4).

mod common;

use std::path::Path;
use std::process::Output;

use common::{parse_json, run_todo, setup_proj, stderr_text, stdout_text};
use serde_json::Value;
use tempfile::TempDir;

/// An invented task list: one open task with the note the planner added when it was made, and no
/// other note.
const WORK: &str = "\
<!-- TEST FIXTURE: invented data, not a real task list -->
<!-- todo-format: 3 -->
# Notes fixture

## Work

### T-001 · Stop button ends running calls
- status: open
- owner: —
- priority: P1 · difficulty: 2
- why: a stopped run must not go on
- note (2026-11-20, planner): added
";

/// Runs `todo` with `args` in `work`.
fn run(home: &Path, work: &Path, args: &[&str]) -> Output {
    run_todo(home, work, args, &[]).expect("run todo")
}

/// Runs `todo` with `args`, which must succeed, and returns its standard output as text.
fn text_of(home: &Path, work: &Path, args: &[&str]) -> String {
    let out = run(home, work, args);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    stdout_text(&out)
}

/// Runs `todo --json` with `args`, which must succeed, and returns the parsed envelope.
fn json_of(home: &Path, work: &Path, args: &[&str]) -> Value {
    let mut all = vec!["--json"];
    all.extend_from_slice(args);
    let out = run(home, work, &all);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    parse_json(&out.stdout)
}

/// [`WORK`] followed by `count` notes of `worker-2` that are dated 2026-11-21 and numbered from 01.
fn with_hand_overs(count: u32) -> String {
    let mut body = WORK.to_string();
    for number in 1..=count {
        body.push_str(&format!(
            "- note (2026-11-21, worker-2): hand-over {number:02}\n"
        ));
    }
    body
}

#[test]
fn a_note_of_another_agent_is_in_the_work_order() {
    let tmp = TempDir::new().expect("tempdir");
    let (home, work, _) = setup_proj(&tmp, WORK);
    text_of(
        &home,
        &work,
        &[
            "--agent",
            "worker-2",
            "note",
            "T-001",
            "wrap every read in this function",
        ],
    );

    let text = text_of(&home, &work, &["--agent", "worker-1", "brief", "T-001"]);
    assert!(text.contains("Notes (newest last):"), "{text}");
    assert!(
        text.lines().any(|line| line.starts_with("- ")
            && line.ends_with(", worker-2: wrap every read in this function")),
        "{text}"
    );
    assert!(!text.contains("planner: added"), "{text}");
    assert!(!text.contains("left out"), "{text}");

    let steps = text.find("Steps: none written.").expect("Steps line");
    let notes = text.find("Notes (newest last):").expect("Notes line");
    let verify = text
        .find("Verify: none; nothing checks this task.")
        .expect("Verify line");
    assert!(steps < notes && notes < verify, "{text}");
}

#[test]
fn a_task_with_only_the_added_note_has_no_notes() {
    let tmp = TempDir::new().expect("tempdir");
    let (home, work, _) = setup_proj(&tmp, WORK);

    let text = text_of(&home, &work, &["brief", "T-001"]);
    assert!(text.contains("Notes: none."), "{text}");

    let json = json_of(&home, &work, &["brief", "T-001"]);
    assert_eq!(json["data"]["notes"], Value::Array(Vec::new()), "{json}");
    assert_eq!(json["data"]["notes_left_out"].as_u64(), Some(0), "{json}");
}

#[test]
fn notes_are_printed_newest_last() {
    let tmp = TempDir::new().expect("tempdir");
    let (home, work, _) = setup_proj(&tmp, WORK);
    text_of(
        &home,
        &work,
        &["--agent", "worker-2", "note", "T-001", "first"],
    );
    text_of(
        &home,
        &work,
        &["--agent", "worker-2", "note", "T-001", "second"],
    );

    let text = text_of(&home, &work, &["brief", "T-001"]);
    let first = text.find("worker-2: first").expect("first note");
    let second = text.find("worker-2: second").expect("second note");
    assert!(first < second, "{text}");
}

#[test]
fn only_the_ten_newest_notes_are_printed() {
    let tmp = TempDir::new().expect("tempdir");
    let (home, work, _) = setup_proj(&tmp, &with_hand_overs(12));

    let text = text_of(&home, &work, &["brief", "T-001"]);
    assert!(
        text.contains("(2 older notes left out; todo show T-001 prints them)"),
        "{text}"
    );
    assert!(text.contains("hand-over 03"), "{text}");
    assert!(text.contains("hand-over 12"), "{text}");
    assert!(!text.contains("hand-over 01"), "{text}");
    assert!(!text.contains("hand-over 02"), "{text}");

    let json = json_of(&home, &work, &["brief", "T-001"]);
    let notes = json["data"]["notes"].as_array().expect("notes array");
    assert_eq!(notes.len(), 10, "{json}");
    assert_eq!(notes[0]["text"], "hand-over 03", "{json}");
    assert_eq!(notes[9]["text"], "hand-over 12", "{json}");
    assert_eq!(notes[9]["agent"], "worker-2", "{json}");
    assert_eq!(notes[9]["date"], "2026-11-21", "{json}");
    assert_eq!(json["data"]["notes_left_out"].as_u64(), Some(2), "{json}");
}

#[test]
fn one_note_left_out_is_named_in_the_singular() {
    let tmp = TempDir::new().expect("tempdir");
    let (home, work, _) = setup_proj(&tmp, &with_hand_overs(11));

    let text = text_of(&home, &work, &["brief", "T-001"]);
    assert!(
        text.contains("(1 older note left out; todo show T-001 prints them)"),
        "{text}"
    );
}

#[test]
fn claim_and_next_print_the_notes_too() {
    let tmp = TempDir::new().expect("tempdir");
    let (home, work, _) = setup_proj(&tmp, WORK);
    text_of(
        &home,
        &work,
        &["--agent", "worker-2", "note", "T-001", "mind the lock"],
    );

    let next = text_of(
        &home,
        &work,
        &[
            "--agent",
            "worker-1",
            "next",
            "--brief",
            "--max-difficulty",
            "5",
        ],
    );
    assert!(next.contains("worker-2: mind the lock"), "{next}");

    let claim = text_of(
        &home,
        &work,
        &["--agent", "worker-1", "claim", "T-001", "--brief"],
    );
    assert!(claim.contains("worker-2: mind the lock"), "{claim}");
}
