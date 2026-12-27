//! CLI tests for the entries that `todo waves` lists apart, the markers of level and detail, and that
//! wave one agrees with `next` (T-163; R-WAVE-1, R-DEP-1, R-DETAIL-2).

mod common;
#[path = "support/waves.rs"]
mod waves_support;

use common::{parse_json, run_todo, stderr_text};
use serde_json::Value;
use std::fs;
use std::path::Path;
use tempfile::TempDir;
use waves_support::{EVERYTHING, doc, project, task, wave_of, waves_json};

/// The detail a task at the lowest level needs (`why`, `accept`, `steps`, `verify`).
const DETAIL: &str = "\
- why: the reason for the work
- accept: the result is visible
- steps:
  1. open the file
  2. make the change
- verify: cargo test
";

/// The reason task `id` is listed apart, or `None` when it is not.
fn apart_reason(json: &Value, id: &str) -> Option<String> {
    json["data"]["apart"]
        .as_array()
        .expect("apart")
        .iter()
        .find(|a| a["id"] == id)
        .map(|a| a["reason"].as_str().expect("reason").to_string())
}

/// The `missing` list of task `id` in the waves or in the chain, or `None` when it is not shown.
fn missing_of(json: &Value, id: &str) -> Option<Vec<String>> {
    let placed = json["data"]["waves"]
        .as_array()
        .expect("waves")
        .iter()
        .flat_map(|w| w["lanes"].as_array().expect("lanes").iter())
        .flat_map(|lane| lane.as_array().expect("lane").iter());
    placed.into_iter().find(|t| t["id"] == id).map(|t| {
        t["missing"]
            .as_array()
            .expect("missing")
            .iter()
            .map(|m| m.as_str().expect("text").to_string())
            .collect()
    })
}

#[test]
fn blocked_tasks_and_tasks_below_a_blocked_milestone_are_listed_apart() {
    let tmp = TempDir::new().expect("tempdir");
    let body = format!(
        "{}{}{}{}{}",
        task(
            "T-001",
            "Blocked for now",
            "- status: blocked\n- owner: —\n- priority: P1\n- difficulty: 3\n- note (2026-11-20, bob): blocked — no key\n"
        ),
        task(
            "T-002",
            "Given back",
            "- status: blocked\n- owner: —\n- priority: P1\n- difficulty: 3\n- note (2026-11-20, bob): stuck — the file is gone\n"
        ),
        task(
            "T-010",
            "A blocked milestone",
            "- type: milestone\n- status: blocked\n- priority: P1\n- goal: stopped\n"
        ),
        task(
            "T-011",
            "Below it",
            "- status: open\n- priority: P1\n- difficulty: 3\n- milestone: T-010\n"
        ),
        task(
            "T-003",
            "Free to go",
            "- status: open\n- priority: P1\n- difficulty: 3\n"
        ),
    );
    let (home, work) = project(&tmp, &body);
    let json = waves_json(&home, &work, &[]);
    assert_eq!(
        apart_reason(&json, "T-001").as_deref(),
        Some("blocked: no key")
    );
    assert_eq!(
        apart_reason(&json, "T-002").as_deref(),
        Some("given back: the file is gone")
    );
    assert_eq!(
        apart_reason(&json, "T-011").as_deref(),
        Some("below blocked milestone T-010")
    );
    assert_eq!(wave_of(&json, "T-003"), Some(1));
    // The blocked milestone itself is not a task, so it is not listed.
    assert!(apart_reason(&json, "T-010").is_none());
}

#[test]
fn a_task_waiting_on_a_blocked_or_missing_task_is_apart_with_the_reason() {
    let tmp = TempDir::new().expect("tempdir");
    let body = format!(
        "{}{}{}",
        task(
            "T-001",
            "Blocked",
            "- status: blocked\n- owner: —\n- priority: P1\n- difficulty: 3\n- note (2026-11-20, bob): blocked — wait\n"
        ),
        task(
            "T-002",
            "Waits on blocked",
            "- status: open\n- priority: P1\n- difficulty: 3\n- depends: T-001\n"
        ),
        task(
            "T-003",
            "Waits on nothing there",
            "- status: open\n- priority: P1\n- difficulty: 3\n- depends: T-404\n"
        ),
    );
    let (home, work) = project(&tmp, &body);
    let json = waves_json(&home, &work, &[]);
    assert_eq!(
        apart_reason(&json, "T-002").as_deref(),
        Some("waits on T-001")
    );
    assert_eq!(
        apart_reason(&json, "T-003").as_deref(),
        Some("depends on T-404, which does not exist")
    );
}

#[test]
fn a_dependency_cycle_is_apart_and_the_tasks_waiting_on_it_say_so() {
    let tmp = TempDir::new().expect("tempdir");
    let body = format!(
        "{}{}{}",
        task(
            "T-001",
            "Ping",
            "- status: open\n- priority: P1\n- difficulty: 3\n- depends: T-002\n"
        ),
        task(
            "T-002",
            "Pong",
            "- status: open\n- priority: P1\n- difficulty: 3\n- depends: T-001\n"
        ),
        task(
            "T-003",
            "Behind the cycle",
            "- status: open\n- priority: P1\n- difficulty: 3\n- depends: T-002\n"
        ),
    );
    let (home, work) = project(&tmp, &body);
    let json = waves_json(&home, &work, &[]);
    assert_eq!(
        apart_reason(&json, "T-001").as_deref(),
        Some("in a dependency cycle: T-001 -> T-002 -> T-001")
    );
    assert_eq!(
        apart_reason(&json, "T-002").as_deref(),
        Some("in a dependency cycle: T-001 -> T-002 -> T-001")
    );
    assert_eq!(
        apart_reason(&json, "T-003").as_deref(),
        Some("waits on T-002")
    );
}

#[test]
fn a_task_that_waits_on_its_own_milestone_is_in_a_cycle() {
    let tmp = TempDir::new().expect("tempdir");
    let body = format!(
        "{}{}",
        task(
            "T-100",
            "The milestone",
            "- type: milestone\n- status: open\n- priority: P1\n- goal: the thing\n"
        ),
        task(
            "T-101",
            "Child that waits on the milestone",
            "- status: open\n- priority: P1\n- difficulty: 3\n- milestone: T-100\n- depends: T-100\n"
        ),
    );
    let (home, work) = project(&tmp, &body);
    let json = waves_json(&home, &work, &[]);
    assert_eq!(
        apart_reason(&json, "T-101").as_deref(),
        Some("in a dependency cycle: T-100 -> T-101 -> T-100")
    );
}

#[test]
fn a_task_without_a_level_is_held_back_as_next_holds_it_back() {
    let tmp = TempDir::new().expect("tempdir");
    let body = format!(
        "{}{}",
        task("T-001", "No level", "- status: open\n- priority: P1\n"),
        task(
            "T-002",
            "Waits on the task without a level",
            "- status: open\n- priority: P1\n- difficulty: 3\n- depends: T-001\n"
        ),
    );
    let (home, work) = project(&tmp, &body);
    let json = waves_json(&home, &work, &[]);
    // Without a level the task is in no wave, with the reason that says how to give it one.
    assert_eq!(wave_of(&json, "T-001"), None);
    assert_eq!(
        apart_reason(&json, "T-001").as_deref(),
        Some("no level: give it one with todo set T-001 --difficulty <level>")
    );
    assert_eq!(
        apart_reason(&json, "T-002").as_deref(),
        Some("waits on T-001")
    );
    // `next` and `list --ready` hold the task back too: the same rule (R-LEVEL-1).
    assert!(ready_ids(&home, &work).is_empty());
    let next = run_todo(&home, &work, &["next", "--json"], &[]).expect("run next");
    assert!(next.status.success(), "stderr: {}", stderr_text(&next));
    assert!(parse_json(&next.stdout)["data"]["task"].is_null());
    // Once it has a level it is placed in wave 1, as `next` now hands it out.
    let body = format!(
        "{}{}",
        task(
            "T-001",
            "No level",
            "- status: open\n- priority: P1\n- difficulty: 3\n"
        ),
        task(
            "T-002",
            "Waits on the task without a level",
            "- status: open\n- priority: P1\n- difficulty: 3\n- depends: T-001\n"
        ),
    );
    fs::write(work.join("TODO.md"), doc(&body)).expect("rewrite TODO.md");
    let json = waves_json(&home, &work, &[]);
    assert_eq!(wave_of(&json, "T-001"), Some(1));
    assert_eq!(wave_of(&json, "T-002"), Some(2));
    assert_eq!(ready_ids(&home, &work), vec!["T-001"]);
}

#[test]
fn at_the_lowest_level_the_detail_rule_marks_what_is_missing() {
    let tmp = TempDir::new().expect("tempdir");
    let body = format!(
        "{}{}{}{}{}",
        // Complete: nothing missing.
        task(
            "T-001",
            "Complete",
            &format!(
                "- status: open\n- priority: P1\n- difficulty: 1\n- files: src/a.rs\n{DETAIL}"
            )
        ),
        // Missing why, steps and verify.
        task(
            "T-002",
            "Thin",
            "- status: open\n- priority: P1\n- difficulty: 1\n- files: src/b.rs\n- accept: done\n"
        ),
        // Four single files: too many.
        task(
            "T-003",
            "Too many files",
            &format!(
                "- status: open\n- priority: P1\n- difficulty: 1\n- files: a.rs, b.rs, c.rs, d.rs\n{DETAIL}"
            )
        ),
        // A pattern, which names more than one file.
        task(
            "T-005",
            "A pattern",
            &format!(
                "- status: open\n- priority: P1\n- difficulty: 1\n- files: src/*.rs\n{DETAIL}"
            )
        ),
        // Above the lowest level, nothing is checked.
        task(
            "T-004",
            "Level two",
            "- status: open\n- priority: P1\n- difficulty: 2\n"
        ),
    );
    let (home, work) = project(&tmp, &body);
    let json = waves_json(&home, &work, &[]);
    assert_eq!(missing_of(&json, "T-001"), Some(vec![]));
    assert_eq!(
        missing_of(&json, "T-002"),
        Some(vec![
            "why".to_string(),
            "steps".to_string(),
            "verify".to_string()
        ])
    );
    assert_eq!(
        missing_of(&json, "T-003"),
        Some(vec!["files: more than 3".to_string()])
    );
    assert_eq!(
        missing_of(&json, "T-005"),
        Some(vec!["files: folder or pattern".to_string()])
    );
    assert_eq!(missing_of(&json, "T-004"), Some(vec![]));
    // Marked tasks are still placed.
    assert_eq!(wave_of(&json, "T-002"), Some(1));
}

/// `todo list --ready --json` as the IDs of the tasks `next` could hand out (T-171).
fn ready_ids(home: &Path, work: &Path) -> Vec<String> {
    let out = run_todo(home, work, &["list", "--ready", "--json"], &[]).expect("run list --ready");
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    parse_json(&out.stdout)["data"]["tasks"]
        .as_array()
        .expect("tasks")
        .iter()
        .map(|t| t["id"].as_str().expect("id").to_string())
        .collect()
}

/// Milestones that hold their tasks back (R-MILE-6): a done one, a dropped one, and an open one
/// nested under the done one. Plus a task free to go, a dependency on the done milestone, and a
/// task that waits on a held-back one.
const HELD_BACK: &str = "\
### T-100 · Done milestone
- type: milestone
- status: done
- priority: P1
- goal: finished

### T-101 · Open child of the done milestone
- status: open
- priority: P1
- difficulty: 3
- milestone: T-100

### T-110 · Dropped milestone
- type: milestone
- status: dropped
- priority: P1
- goal: dropped

### T-111 · Child of the dropped milestone
- status: open
- priority: P1
- difficulty: 3
- milestone: T-110

### T-120 · Open milestone under the done one
- type: milestone
- status: open
- priority: P1
- goal: a part of the work
- milestone: T-100

### T-121 · Nested under the open milestone
- status: open
- priority: P1
- difficulty: 3
- milestone: T-120

### T-130 · Free task
- status: open
- priority: P1
- difficulty: 3

### T-150 · Depends on the done milestone
- status: open
- priority: P1
- difficulty: 3
- depends: T-100

### T-160 · Waits on a held-back task
- status: open
- priority: P1
- difficulty: 3
- depends: T-101
";

#[test]
fn tasks_below_a_done_or_dropped_milestone_are_apart_as_next_holds_them_back() {
    let tmp = TempDir::new().expect("tempdir");
    let (home, work) = project(&tmp, HELD_BACK);
    let json = waves_json(&home, &work, &[]);
    assert_eq!(
        apart_reason(&json, "T-101").as_deref(),
        Some("below done milestone T-100")
    );
    assert_eq!(
        apart_reason(&json, "T-111").as_deref(),
        Some("below dropped milestone T-110")
    );
    // The nearest milestone that holds the task back gives the reason, here through an open one.
    assert_eq!(
        apart_reason(&json, "T-121").as_deref(),
        Some("below done milestone T-100")
    );
    assert_eq!(
        apart_reason(&json, "T-160").as_deref(),
        Some("waits on T-101")
    );
    for held in ["T-101", "T-111", "T-121", "T-160"] {
        assert_eq!(wave_of(&json, held), None, "{held} is in no wave");
    }
    assert_eq!(wave_of(&json, "T-130"), Some(1));
    assert_eq!(
        wave_of(&json, "T-150"),
        Some(1),
        "a dependency on a done milestone is satisfied"
    );
    assert_eq!(ready_ids(&home, &work), vec!["T-130", "T-150"]);
}

/// Every task that `next` could hand out is in wave 1, on both the fixture with held-back milestones
/// and the one that covers every kind of entry (T-171: waves and next use one readiness rule).
#[test]
fn every_task_next_can_hand_out_is_placed_in_wave_one() {
    for body in [HELD_BACK, EVERYTHING] {
        let tmp = TempDir::new().expect("tempdir");
        let (home, work) = project(&tmp, body);
        let json = waves_json(&home, &work, &[]);
        let ready = ready_ids(&home, &work);
        assert!(!ready.is_empty(), "the fixture has tasks next can hand out");
        for id in &ready {
            assert_eq!(
                wave_of(&json, id),
                Some(1),
                "{id} is ready, so it is in wave 1"
            );
        }
    }
}
