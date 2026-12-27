//! CLI tests for values that hold the part separator, and for lines that join fields without a priority
//! (T-178, GitHub issue 24): each gets a line of its own.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

#[path = "support/combined_line.rs"]
mod combined_line_support;
mod common;

use combined_line_support::{doc, ok, written};
use common::{parse_json, read_text, run_todo, setup_proj, stderr_text, stdout_text};
use std::path::Path;
use tempfile::TempDir;

// T-178: a value that holds the part separator gets a line of its own, wherever it is written.

/// The `check` output of a project, stdout and stderr together.
fn check_text(home: &Path, work: &Path) -> String {
    let out = run_todo(home, work, &["check"], &[]).unwrap();
    format!("{}{}", stdout_text(&out), stderr_text(&out))
}

#[test]
fn set_goal_with_the_separator_moves_out_of_the_combined_line() {
    let tmp = TempDir::new().unwrap();
    let body = "### T-001 · Renderer\n- status: open\n- owner: —\n\
                - priority: P1 · type: milestone · goal: old goal · area: ui\n";
    let (home, work, file) = setup_proj(&tmp, &doc(body));

    ok(
        &home,
        &work,
        &[
            "--agent",
            "t-agent",
            "set",
            "T-001",
            "--goal",
            "lights · shadows",
        ],
    );
    assert_eq!(
        read_text(&file),
        written(
            "### T-001 · Renderer\n- status: open\n- owner: —\n\
             - priority: P1 · type: milestone · area: ui\n- goal: lights · shadows\n"
        ),
        "the goal keeps its whole value, on a line of its own"
    );
    let show = parse_json(&ok(&home, &work, &["--json", "show", "T-001"]).stdout);
    assert_eq!(show["data"]["goal"], "lights · shadows");
    assert_eq!(show["data"]["type"], "milestone");
    assert!(!check_text(&home, &work).contains("not key: value"));
}

#[test]
fn set_type_and_area_with_the_separator_move_out_of_the_combined_line() {
    let tmp = TempDir::new().unwrap();
    let body = "### T-001 · Lighting\n- status: open\n- owner: —\n\
                - priority: P1 · difficulty: 2 · type: feature · area: ui\n";
    let (home, work, file) = setup_proj(&tmp, &doc(body));

    ok(
        &home,
        &work,
        &[
            "--agent",
            "t-agent",
            "set",
            "T-001",
            "--type",
            "dev · ops",
            "--area",
            "web · api",
        ],
    );
    let text = read_text(&file);
    assert!(
        text.contains("- priority: P1 · difficulty: 2\n- type: dev · ops\n- area: web · api\n"),
        "{text}"
    );
    let show = parse_json(&ok(&home, &work, &["--json", "show", "T-001"]).stdout);
    assert_eq!(show["data"]["type"], "dev · ops");
    assert_eq!(show["data"]["area"], "web · api");
    assert!(!check_text(&home, &work).contains("not key: value"));
}

#[test]
fn a_new_type_with_the_separator_is_not_added_to_the_combined_line() {
    let tmp = TempDir::new().unwrap();
    let body = "### T-001 · Lighting\n- status: open\n- owner: —\n- priority: P1 · area: ui\n";
    let (home, work, file) = setup_proj(&tmp, &doc(body));

    ok(
        &home,
        &work,
        &["--agent", "t-agent", "set", "T-001", "--type", "dev · ops"],
    );
    assert_eq!(
        read_text(&file),
        written(
            "### T-001 · Lighting\n- status: open\n- owner: —\n\
             - priority: P1 · area: ui\n- type: dev · ops\n"
        )
    );
    assert!(!check_text(&home, &work).contains("not key: value"));
}

#[test]
fn a_priority_with_the_separator_is_refused_and_the_file_stays() {
    let tmp = TempDir::new().unwrap();
    let body = "### T-001 · Lighting\n- status: open\n- owner: —\n- priority: P1\n";
    let (home, work, file) = setup_proj(&tmp, &doc(body));
    let before = read_text(&file);

    let out = run_todo(
        &home,
        &work,
        &[
            "--json",
            "--agent",
            "t-agent",
            "set",
            "T-001",
            "--priority",
            "P1 · x",
        ],
        &[],
    )
    .unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", stdout_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "BAD_VALUE", "{json}");
    assert_eq!(
        read_text(&file),
        before,
        "a refused priority writes nothing"
    );
}

#[test]
fn add_puts_a_type_or_an_area_with_the_separator_on_lines_of_their_own() {
    let tmp = TempDir::new().unwrap();
    let body = "### T-001 · Renderer\n- status: open\n- owner: —\n- priority: P1\n";
    let (home, work, file) = setup_proj(&tmp, &doc(body));

    ok(
        &home,
        &work,
        &[
            "--agent",
            "t-agent",
            "add",
            "--title",
            "Lighting",
            "--priority",
            "P1",
            "--difficulty",
            "2",
            "--type",
            "dev · ops",
            "--area",
            "web · api",
        ],
    );
    let text = read_text(&file);
    assert!(
        text.contains(
            "### T-002 · Lighting\n- status: open\n- owner: —\n\
             - priority: P1 · difficulty: 2\n- type: dev · ops\n- area: web · api\n"
        ),
        "{text}"
    );
    let show = parse_json(&ok(&home, &work, &["--json", "show", "T-002"]).stdout);
    assert_eq!(show["data"]["type"], "dev · ops");
    assert_eq!(show["data"]["area"], "web · api");
    assert!(!check_text(&home, &work).contains("not key: value"));
}

#[test]
fn ask_puts_an_area_with_the_separator_on_a_line_of_its_own() {
    let tmp = TempDir::new().unwrap();
    let body = "### T-001 · Renderer\n- status: open\n- owner: —\n- priority: P1\n";
    let (home, work, file) = setup_proj(&tmp, &doc(body));

    ok(
        &home,
        &work,
        &[
            "--agent",
            "t-agent",
            "ask",
            "Should it glow?",
            "--area",
            "web · api",
            "--about",
            "T-001",
        ],
    );
    let text = read_text(&file);
    assert!(
        text.contains("- type: question\n- area: web · api\n- about: T-001\n"),
        "{text}"
    );
    assert!(!check_text(&home, &work).contains("not key: value"));
}

// GitHub issue 24: only a line that starts with `priority:` is split at the dots, so without a priority
// every field needs a line of its own (`docs/format.md` §8).

#[test]
fn a_milestone_added_with_an_area_and_no_priority_can_hold_tasks() {
    let tmp = TempDir::new().unwrap();
    let (home, work, file) = setup_proj(&tmp, &doc(""));

    ok(
        &home,
        &work,
        &[
            "--agent",
            "t-agent",
            "add",
            "--title",
            "Renderer",
            "--type",
            "milestone",
            "--area",
            "ui",
            "--goal",
            "a lit scene",
        ],
    );
    let text = read_text(&file);
    assert!(
        text.contains("- owner: —\n- type: milestone\n- area: ui\n- goal: a lit scene\n"),
        "{text}"
    );
    ok(
        &home,
        &work,
        &[
            "--agent",
            "t-agent",
            "add",
            "--title",
            "Lighting",
            "--priority",
            "P2",
            "--difficulty",
            "1",
            "--milestone",
            "T-001",
        ],
    );
}

#[test]
fn add_from_reads_back_every_mix_of_priority_difficulty_type_and_area() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, &doc(""));
    std::fs::write(work.join("todo.toml"), "required_fields = []\n").unwrap();

    let fields = [
        ("priority", "P1"),
        ("difficulty", "2"),
        ("type", "bug"),
        ("area", "ui"),
    ];
    let given = |mix: usize, index: usize| mix & (1 << index) != 0;
    let mut entries = String::new();
    for mix in 0..16 {
        let mut entry = serde_json::json!({ "title": format!("Mix {mix}") });
        for (index, (key, value)) in fields.iter().enumerate() {
            if given(mix, index) {
                entry[*key] = (*value).into();
            }
        }
        entries.push_str(&format!("{entry}\n"));
    }
    let list = work.join("tasks.jsonl");
    std::fs::write(&list, entries).unwrap();
    ok(
        &home,
        &work,
        &[
            "--agent",
            "t-agent",
            "add",
            "--from",
            list.to_str().unwrap(),
        ],
    );

    for mix in 0..16 {
        let id = format!("T-{:03}", mix + 1);
        let show = parse_json(&ok(&home, &work, &["--json", "show", &id]).stdout);
        for (index, (key, value)) in fields.iter().enumerate() {
            let expected = if given(mix, index) {
                serde_json::json!(value)
            } else {
                serde_json::Value::Null
            };
            assert_eq!(show["data"][*key], expected, "{key} of mix {mix}: {show}");
        }
    }
}

#[test]
fn a_question_asked_with_an_area_and_no_priority_stays_a_question() {
    let tmp = TempDir::new().unwrap();
    let (home, work, file) = setup_proj(&tmp, &doc(""));

    ok(
        &home,
        &work,
        &[
            "--agent",
            "t-agent",
            "ask",
            "Should it glow?",
            "--area",
            "ui",
        ],
    );
    let text = read_text(&file);
    assert!(
        text.contains("- owner: —\n- type: question\n- area: ui\n"),
        "{text}"
    );
    ok(
        &home,
        &work,
        &["--agent", "t-agent", "answer", "T-001", "Yes."],
    );
}

#[test]
fn check_reports_fields_joined_without_a_priority_and_its_command_repairs_them() {
    let tmp = TempDir::new().unwrap();
    let body = "### T-001 · Renderer\n- status: open\n- owner: —\n- type: milestone · area: web api\n\
                ### T-002 · Lighting\n- status: open\n- owner: —\n- difficulty: 2 · type: bug · area: ui\n\
                ### T-003 · A type with a dot\n- status: open\n- owner: —\n- type: dev · ops\n";
    let (home, work, file) = setup_proj(&tmp, &doc(body));

    let out = run_todo(&home, &work, &["check"], &[]).unwrap();
    let text = format!("{}{}", stdout_text(&out), stderr_text(&out));
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(
        text.contains(
            "TODO.md:9: the type line of T-001 holds several fields and is read as one value; \
             write them apart with todo set T-001 --type milestone --area \"web api\""
        ),
        "{text}"
    );
    assert!(
        text.contains("todo set T-002 --difficulty 2 --type bug --area ui"),
        "{text}"
    );
    assert!(!text.contains("the type line of T-003"), "{text}");

    // The commands that the messages name.
    let first = ["--type", "milestone", "--area", "web api"];
    let second = ["--difficulty", "2", "--type", "bug", "--area", "ui"];
    for (id, options) in [("T-001", &first[..]), ("T-002", &second[..])] {
        let mut args = vec!["--agent", "t-agent", "set", id];
        args.extend_from_slice(options);
        ok(&home, &work, &args);
    }
    let text = read_text(&file);
    assert!(
        text.contains("- type: milestone\n- area: web api\n"),
        "{text}"
    );
    assert!(
        text.contains("- difficulty: 2\n- type: bug\n- area: ui\n"),
        "{text}"
    );
    assert!(!check_text(&home, &work).contains("holds several fields"));
}
