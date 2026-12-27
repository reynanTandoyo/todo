//! Helpers for the tests that archive milestone trees.
#![allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use crate::common::{read_todo, run_todo, setup_proj};
use serde_json::Value;
use std::path::PathBuf;
use std::process::Output;
use tempfile::TempDir;

/// Fixed clock for note dates and ages (`TODO_TEST_NOW`, test-hooks feature).
pub const NOW: &str = "2026-11-18T10:00:00+01:00";

pub const FIXTURE: &str = "<!-- TEST FIXTURE: invented data, not a real task list -->\n";

/// One invented entry of the task list.
pub struct Entry {
    pub id: &'static str,
    pub title: &'static str,
    pub status: &'static str,
    /// `milestone` for a milestone (it gets a goal); `task` for anything else.
    pub kind: &'static str,
    /// The parent's ID, or `""` for an entry outside any milestone.
    pub parent: &'static str,
    /// The date of its only note (`YYYY-MM-DD`); ages for `--older-than` come from it.
    pub date: &'static str,
    /// The section heading the entry sits under.
    pub section: &'static str,
}

pub fn entry(
    id: &'static str,
    title: &'static str,
    status: &'static str,
    kind: &'static str,
    parent: &'static str,
    date: &'static str,
    section: &'static str,
) -> Entry {
    Entry {
        id,
        title,
        status,
        kind,
        parent,
        date,
        section,
    }
}

/// Renders the entries in the order given, with one heading per run of entries in a section.
pub fn render(entries: &[Entry]) -> String {
    let mut text = String::from(FIXTURE);
    let mut current: Option<&str> = None;
    for e in entries {
        if current != Some(e.section) {
            text.push_str(&format!("\n## {}\n\n", e.section));
            current = Some(e.section);
        }
        text.push_str(&format!(
            "### {} · {}\n- status: {}\n- owner: —\n",
            e.id, e.title, e.status
        ));
        if e.kind == "milestone" {
            text.push_str("- priority: P1 · type: milestone\n");
            text.push_str("- goal: the test scene renders with lighting\n");
        } else {
            text.push_str("- priority: P1\n");
        }
        if !e.parent.is_empty() {
            text.push_str(&format!("- milestone: {}\n", e.parent));
        }
        text.push_str(&format!("- note ({}, planner): recorded\n\n", e.date));
    }
    text
}

/// The standard tree. T-001 (milestone) holds T-002 (milestone), which holds T-003, and T-004 (task,
/// under "Later"). T-005 is a finished entry outside any milestone and T-006 is open. `s` gives the
/// statuses of T-001 to T-004.
pub fn standard(s: [&'static str; 4]) -> Vec<Entry> {
    vec![
        entry(
            "T-001",
            "Develop the renderer",
            s[0],
            "milestone",
            "",
            "2026-10-01",
            "Now",
        ),
        entry(
            "T-002",
            "Lighting",
            s[1],
            "milestone",
            "T-001",
            "2026-10-02",
            "Now",
        ),
        entry(
            "T-003",
            "C shader",
            s[2],
            "task",
            "T-002",
            "2026-10-03",
            "Now",
        ),
        entry(
            "T-004",
            "GPU compiler",
            s[3],
            "task",
            "T-001",
            "2026-10-04",
            "Later",
        ),
        entry(
            "T-005",
            "Unrelated cleanup",
            "done",
            "task",
            "",
            "2026-10-05",
            "Later",
        ),
        entry(
            "T-006",
            "Open chore",
            "open",
            "task",
            "",
            "2026-10-06",
            "Later",
        ),
    ]
}

pub struct Proj {
    pub _tmp: TempDir,
    pub home: PathBuf,
    pub work: PathBuf,
}

pub fn proj(entries: &[Entry]) -> Proj {
    let tmp = TempDir::new().unwrap();
    let (home, work, _todo) = setup_proj(&tmp, &render(entries));
    Proj {
        _tmp: tmp,
        home,
        work,
    }
}

/// Runs `todo <args>` with the fixed clock.
pub fn run(p: &Proj, args: &[&str]) -> Output {
    run_todo(&p.home, &p.work, args, &[("TODO_TEST_NOW", NOW)]).unwrap()
}

/// Runs `todo --json <args>` with the fixed clock.
pub fn run_json(p: &Proj, args: &[&str]) -> Output {
    let mut all = vec!["--json"];
    all.extend_from_slice(args);
    run(p, &all)
}

/// Runs a real archive: `archive --yes --agent coordinator` plus `extra` options.
pub fn archive_yes(p: &Proj, extra: &[&str]) -> Output {
    let mut args = vec!["archive"];
    args.extend_from_slice(extra);
    args.extend_from_slice(&["--yes", "--agent", "coordinator"]);
    let out = run_json(p, &args);
    assert_eq!(
        out.status.code(),
        Some(0),
        "archive failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    out
}

/// The `id` of each entry in a JSON list, in order.
pub fn ids(list: &Value) -> Vec<&str> {
    list.as_array()
        .unwrap()
        .iter()
        .map(|v| v["id"].as_str().unwrap())
        .collect()
}

/// Whether TODO.md holds the entry `id` as a heading.
pub fn in_todo(p: &Proj, id: &str) -> bool {
    let heading = format!("### {id} · ");
    read_todo(&p.work)
        .lines()
        .any(|l| l.starts_with(heading.as_str()))
}
