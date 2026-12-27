//! CLI integration tests for the milestone tree views (T-088; R-MILE-3, R-KIND-3, R-READ-4):
//! `todo tree` in text and nested JSON. Every fixture is invented.

mod common;
#[path = "support/tree.rs"]
mod tree_support;

use common::stdout_text;
use std::fs;
use tree_support::{FIXTURE, assert_refused, listed_ids, proj, run, run_json, tree_fixture};

#[test]
fn tree_prints_milestones_with_goal_progress_and_areas_indented_by_depth() {
    let p = proj(&tree_fixture());
    let out = run(&p, &["tree"]);
    assert_eq!(out.status.code(), Some(0), "{}", stdout_text(&out));
    let expected = "\
T-001    P1  -     open     Develop the renderer  1/2 done
  goal: the test scene renders with lighting at 60 frames per second
  T-002  P1  -     open     Lighting  1/1 done
    goal: point and directional lights match the reference images
  T-004  P2  hard  open     GPU compiler  [gpu]
T-006    P2  -     claimed  Write the docs  [docs]
2 milestones, 2 tasks

questions (1):
  T-008 [open] · Renderer question (about T-001)
ideas (1):
  T-009 [open] · Try a new idea
";
    assert_eq!(stdout_text(&out), expected);
}

#[test]
fn tree_all_shows_done_and_dropped_entries_without_changing_progress() {
    let p = proj(&tree_fixture());
    let out = stdout_text(&run(&p, &["tree", "--all"]));
    assert!(out.contains("T-003  P1  -     done"), "{out}");
    assert!(out.contains("T-005"), "{out}");
    assert!(out.contains("T-007"), "{out}");
    let milestone_line = out
        .lines()
        .find(|l| l.starts_with("T-001"))
        .unwrap_or_default();
    assert!(
        milestone_line.ends_with("Develop the renderer  1/2 done"),
        "T-001 progress must stay 1/2 with --all: {out}"
    );
    // T-001 and T-002 are milestones; the tasks are T-003, T-004, T-005, T-006 and T-007.
    assert!(out.contains("2 milestones, 5 tasks"), "{out}");
}

#[test]
fn tree_with_a_milestone_shows_that_milestone_and_only_what_is_below_it() {
    let p = proj(&tree_fixture());
    let out = run(&p, &["tree", "T-002"]);
    assert_eq!(out.status.code(), Some(0));
    let expected = "\
T-002  P1  open  Lighting  1/1 done
  goal: point and directional lights match the reference images
1 milestone, 0 tasks
";
    assert_eq!(stdout_text(&out), expected);
}

#[test]
fn tree_area_shows_only_matching_tasks_with_the_milestones_above_them() {
    let p = proj(&tree_fixture());
    let out = run(&p, &["tree", "--area", "gpu"]);
    assert_eq!(out.status.code(), Some(0));
    let expected = "\
T-001    P1  -     open  Develop the renderer  1/2 done
  goal: the test scene renders with lighting at 60 frames per second
  T-004  P2  hard  open  GPU compiler  [gpu]
1 milestone, 1 task
";
    assert_eq!(stdout_text(&out), expected);
}

#[test]
fn tree_area_list_with_all_brings_done_tasks_in_those_areas_under_their_milestones() {
    let p = proj(&tree_fixture());
    let out = stdout_text(&run(&p, &["tree", "--area", "cli, docs", "--all"]));
    assert!(out.contains("T-001"), "{out}");
    assert!(out.contains("T-002"), "{out}");
    assert!(out.contains("T-003"), "{out}");
    assert!(out.contains("T-006"), "{out}");
    assert!(!out.contains("T-004"), "{out}");
    assert!(!out.contains("questions ("), "{out}");
}

#[test]
fn tree_json_is_nested_with_progress_and_matches_its_snapshot() {
    let p = proj(&tree_fixture());
    let data = run_json(&p, &["tree"]);
    let nodes = data["nodes"].as_array().unwrap();
    assert_eq!(nodes.len(), 2, "top-level milestone then top-level task");
    assert_eq!(nodes[0]["id"], "T-001");
    assert_eq!(nodes[0]["kind"], "milestone");
    assert_eq!(nodes[0]["progress"]["done"], 1);
    assert_eq!(nodes[0]["progress"]["total"], 2);
    assert_eq!(nodes[0]["children"][0]["id"], "T-002");
    assert_eq!(
        nodes[0]["children"][0]["children"]
            .as_array()
            .unwrap()
            .len(),
        0
    );
    assert_eq!(nodes[0]["children"][1]["id"], "T-004");
    assert_eq!(nodes[0]["children"][1]["kind"], "task");
    assert!(nodes[0]["children"][1]["progress"].is_null());
    assert_eq!(nodes[1]["id"], "T-006");
    assert_eq!(data["questions"][0]["about"], "T-001");
    assert_eq!(data["ideas"][0]["id"], "T-009");
    insta::assert_json_snapshot!("tree_json", data);
}

/// An invented `TODO-archive.md`: the finished milestone T-020 with T-021 done and T-022 dropped.
const ARCHIVE: &str = "<!-- TEST FIXTURE: invented data, not a real task list -->\n\
## Archive\n\n\
### T-020 · Old pipeline\n\
- status: done\n\
- owner: —\n\
- priority: P2 · type: milestone\n\
- goal: the old pipeline ships\n\n\
### T-021 · Parser\n\
- status: done\n\
- owner: —\n\
- priority: P2\n\
- milestone: T-020\n\n\
### T-022 · Retired feature\n\
- status: dropped\n\
- owner: —\n\
- priority: P2\n\
- milestone: T-020\n";

#[test]
fn tree_all_also_shows_the_entries_archived_in_todo_archive_md_marked_archived() {
    let p = proj(&tree_fixture());
    fs::write(p.work.join("TODO-archive.md"), ARCHIVE).unwrap();

    let plain = stdout_text(&run(&p, &["tree"]));
    assert!(!plain.contains("T-020"), "{plain}");

    let out = stdout_text(&run(&p, &["tree", "--all"]));
    let milestone_line = out
        .lines()
        .find(|l| l.starts_with("T-020"))
        .unwrap_or_default();
    assert!(
        milestone_line.ends_with("Old pipeline  1/1 done  (archived)"),
        "{out}"
    );
    let task_line = out
        .lines()
        .find(|l| l.trim_start().starts_with("T-021"))
        .unwrap_or_default();
    assert!(task_line.ends_with("Parser  (archived)"), "{out}");
    assert!(out.contains("3 milestones, 7 tasks"), "{out}");
}

#[test]
fn tree_all_shows_a_finished_milestone_tree_that_todo_archive_moved() {
    let body = format!(
        "{FIXTURE}## Now\n\n\
### T-030 · Finished pipeline\n\
- status: done\n\
- owner: —\n\
- priority: P2 · type: milestone\n\
- goal: shipped\n\n\
### T-031 · Step one\n\
- status: done\n\
- owner: —\n\
- priority: P2\n\
- milestone: T-030\n\n\
### T-032 · Dropped step\n\
- status: dropped\n\
- owner: —\n\
- priority: P2\n\
- milestone: T-030\n\n\
### T-033 · Open task\n\
- status: open\n\
- owner: —\n\
- priority: P2\n"
    );
    let p = proj(&body);
    let archived = run(&p, &["--agent", "t088-test", "archive", "--yes"]);
    assert_eq!(
        archived.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&archived.stderr)
    );
    assert!(p.work.join("TODO-archive.md").exists());

    let plain = stdout_text(&run(&p, &["tree"]));
    assert!(!plain.contains("T-030"), "{plain}");
    assert!(plain.contains("T-033"), "{plain}");

    let all = stdout_text(&run(&p, &["tree", "--all"]));
    assert!(
        all.lines()
            .any(|l| l.starts_with("T-030")
                && l.ends_with("Finished pipeline  1/1 done  (archived)")),
        "{all}"
    );
    assert!(
        all.lines()
            .any(|l| l.trim_start().starts_with("T-031") && l.ends_with("Step one  (archived)")),
        "{all}"
    );
    assert_eq!(
        listed_ids(&run_json(
            &p,
            &[
                "list",
                "--archive",
                "--milestone",
                "T-030",
                "--status",
                "all"
            ]
        )),
        vec!["T-031", "T-032"]
    );
}

#[test]
fn tree_finds_an_archived_milestone_only_with_all_and_list_archive_reads_its_tree() {
    let p = proj(&tree_fixture());
    fs::write(p.work.join("TODO-archive.md"), ARCHIVE).unwrap();

    assert_refused(&p, &["tree", "T-020"], "NOT_FOUND");
    let out = run(&p, &["tree", "T-020", "--all"]);
    assert_eq!(out.status.code(), Some(0), "{}", stdout_text(&out));
    let text = stdout_text(&out);
    assert!(
        text.lines()
            .next()
            .unwrap_or_default()
            .ends_with("Old pipeline  1/1 done  (archived)"),
        "{text}"
    );
    assert!(text.contains("1 milestone, 2 tasks"), "{text}");

    assert_refused(
        &p,
        &["list", "--milestone", "T-020", "--status", "all"],
        "NOT_FOUND",
    );
    assert_eq!(
        listed_ids(&run_json(
            &p,
            &[
                "list",
                "--archive",
                "--milestone",
                "T-020",
                "--status",
                "all"
            ]
        )),
        vec!["T-021", "T-022"]
    );
}

#[test]
fn tree_refuses_a_task_that_is_not_a_milestone_an_unknown_one_and_an_empty_area_list() {
    let p = proj(&tree_fixture());
    assert_refused(&p, &["tree", "T-006"], "BAD_VALUE");
    assert_refused(&p, &["tree", "T-999"], "NOT_FOUND");
    assert_refused(&p, &["tree", "--area", " , "], "BAD_VALUE");
}

#[test]
fn tree_terminates_on_a_milestone_cycle_and_shows_each_entry_once() {
    let body = format!(
        "{FIXTURE}## Now\n\n\
### T-001 · Alpha\n\
- status: open\n\
- owner: —\n\
- priority: P1 · type: milestone\n\
- goal: a cycle\n\
- milestone: T-002\n\n\
### T-002 · Beta\n\
- status: open\n\
- owner: —\n\
- priority: P1 · type: milestone\n\
- goal: the other half of the cycle\n\
- milestone: T-001\n\n\
### T-003 · Gamma\n\
- status: open\n\
- owner: —\n\
- priority: P2\n\
- milestone: T-001\n"
    );
    let p = proj(&body);
    let out = run(&p, &["tree"]);
    assert_eq!(out.status.code(), Some(0), "{}", stdout_text(&out));
    let text = stdout_text(&out);
    for id in ["T-001", "T-002", "T-003"] {
        assert_eq!(
            text.matches(id).count(),
            1,
            "{id} should appear once:\n{text}"
        );
    }
}
