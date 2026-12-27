//! CLI tests for ten agents that take tasks along the milestone tree at once, and for the milestones
//! that `done` and `drop` name as ready to close.

mod common;
#[path = "support/ready_tree.rs"]
mod ready_tree_support;

use common::{parse_json, read_todo, run_parallel_todos, setup_proj, stdout_text};
use ready_tree_support::{body, entry, ok, proj, run, run_json};
use serde_json::Value;
use std::collections::HashSet;
use tempfile::TempDir;

/// The status line of the entry `id` in the file text.
fn status_of(text: &str, id: &str) -> String {
    let heading = format!("### {id} ·");
    let mut lines = text.lines().skip_while(|l| !l.starts_with(&heading));
    lines.next();
    lines
        .find(|l| l.starts_with("- status: "))
        .map(|l| l["- status: ".len()..].to_string())
        .unwrap_or_default()
}

#[test]
fn ten_parallel_next_claims_get_ten_different_tasks_along_the_tree() {
    let mut entries = vec![
        entry(
            "T-001",
            "Alpha",
            true,
            "P1",
            "open",
            None,
            "- goal: alpha\n",
        ),
        entry("T-002", "Beta", true, "P1", "open", None, "- goal: beta\n"),
    ];
    for i in 0..4 {
        entries.push(entry(
            &format!("T-{:03}", 3 + i),
            &format!("Alpha task {i}"),
            false,
            "P1",
            "open",
            Some("T-001"),
            "",
        ));
    }
    for i in 0..4 {
        entries.push(entry(
            &format!("T-{:03}", 7 + i),
            &format!("Beta task {i}"),
            false,
            "P1",
            "open",
            Some("T-002"),
            "",
        ));
    }
    entries.push(entry("T-011", "Loose one", false, "P2", "open", None, ""));
    entries.push(entry("T-012", "Loose two", false, "P2", "open", None, ""));

    let tmp = TempDir::new().unwrap();
    let (home, work, _todo) = setup_proj(&tmp, &body(&entries));
    let invocations: Vec<Vec<String>> = (0..10)
        .map(|i| {
            vec![
                "--json".to_string(),
                "next".to_string(),
                "--claim".to_string(),
                "--agent".to_string(),
                format!("worker-{i:02}"),
            ]
        })
        .collect();

    let outputs = run_parallel_todos(&home, &work, &invocations).unwrap();
    let mut picked = HashSet::new();
    for out in &outputs {
        assert!(out.status.success(), "{}", stdout_text(out));
        let j: Value = parse_json(&out.stdout);
        let id = j["data"]["task"]["id"].as_str().unwrap().to_string();
        assert!(picked.insert(id.clone()), "duplicate claim of {id}");
    }
    assert_eq!(picked.len(), 10);

    let text = read_todo(&work);
    assert_eq!(text.matches("- status: claimed").count(), 10);
}

#[test]
fn done_names_a_milestone_ready_to_close_and_never_closes_it() {
    let p = proj(&body(&[
        entry(
            "T-001",
            "Renderer",
            true,
            "P1",
            "open",
            None,
            "- goal: the scene renders\n",
        ),
        entry(
            "T-002",
            "Lighting",
            true,
            "P1",
            "open",
            Some("T-001"),
            "- goal: lights match\n",
        ),
        entry(
            "T-003",
            "Shadow pass",
            false,
            "P1",
            "open",
            Some("T-002"),
            "",
        ),
        entry(
            "T-004",
            "Light probes",
            false,
            "P1",
            "open",
            Some("T-001"),
            "",
        ),
        entry(
            "T-005",
            "Empty milestone",
            true,
            "P2",
            "open",
            None,
            "- goal: nothing below yet\n",
        ),
    ]));

    // The last entry under T-002 is done: T-002 is ready to close, T-001 still waits for T-004.
    let first = stdout_text(&ok(&p, &["done", "T-003", "--agent", "planner"]));
    assert!(first.contains("ready to close: T-002 Lighting"), "{first}");
    assert!(first.contains("todo done T-002"), "{first}");
    assert!(!first.contains("ready to close: T-001"), "{first}");

    let second = stdout_text(&ok(&p, &["done", "T-004", "--agent", "planner"]));
    assert!(!second.contains("ready to close"), "{second}");

    // Closing T-002 makes T-001 ready to close, and the JSON says so.
    let third = parse_json(&run_json(&p, &["done", "T-002", "--agent", "planner"]).stdout);
    assert_eq!(third["data"]["ready_to_close"][0]["id"], "T-001");
    assert_eq!(third["data"]["ready_to_close"][0]["title"], "Renderer");

    // Nothing closed T-001 on its own.
    let shown = parse_json(&run_json(&p, &["show", "T-001"]).stdout);
    assert_eq!(shown["data"]["status"], "open");
    assert_eq!(status_of(&read_todo(&p.work), "T-001"), "open");

    // summary lists it, but not the milestone with nothing below it.
    let summary = parse_json(&run_json(&p, &["summary"]).stdout);
    let closable: Vec<&str> = summary["data"]["ready_to_close"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap())
        .collect();
    assert_eq!(closable, ["T-001"]);
    let text = stdout_text(&run(&p, &["summary"]));
    assert!(text.contains("ready to close (1):"), "{text}");
    assert!(
        text.contains("T-001 · Renderer — todo done T-001"),
        "{text}"
    );

    // Closing it is the owner's decision; afterwards the summary no longer lists it.
    ok(&p, &["done", "T-001", "--agent", "planner"]);
    let after = parse_json(&run_json(&p, &["summary"]).stdout);
    assert!(after["data"].get("ready_to_close").is_none());
}

#[test]
fn drop_that_finishes_the_last_entry_names_the_milestone_too() {
    let p = proj(&body(&[
        entry(
            "T-010",
            "Scope",
            true,
            "P1",
            "open",
            None,
            "- goal: the cut list\n",
        ),
        entry("T-011", "Keep", false, "P1", "open", Some("T-010"), ""),
        entry("T-012", "Cut", false, "P2", "open", Some("T-010"), ""),
    ]));

    let first = stdout_text(&ok(
        &p,
        &[
            "drop",
            "T-011",
            "--note",
            "not needed",
            "--agent",
            "planner",
        ],
    ));
    assert!(!first.contains("ready to close"), "{first}");

    let second = stdout_text(&ok(
        &p,
        &["drop", "T-012", "--note", "cut too", "--agent", "planner"],
    ));
    assert!(second.contains("ready to close: T-010 Scope"), "{second}");
    assert_eq!(status_of(&read_todo(&p.work), "T-010"), "open");
}
