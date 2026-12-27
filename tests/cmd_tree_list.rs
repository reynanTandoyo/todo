//! CLI tests for the milestone tree in `list` and `summary`.

mod common;
#[path = "support/tree.rs"]
mod tree_support;

use common::{run_todo, stdout_text};
use std::fs;
use tempfile::TempDir;
use tree_support::{FIXTURE, assert_refused, listed_ids, proj, run, run_json, tree_fixture};

#[test]
fn list_milestone_lists_everything_below_at_any_depth_and_refuses_a_task() {
    let p = proj(&tree_fixture());
    assert_eq!(
        listed_ids(&run_json(&p, &["list", "--milestone", "T-001"])),
        vec!["T-002", "T-004"]
    );
    assert_eq!(
        listed_ids(&run_json(
            &p,
            &["list", "--milestone", "T-001", "--status", "all"]
        )),
        vec!["T-002", "T-003", "T-004", "T-005"]
    );
    assert_eq!(
        listed_ids(&run_json(
            &p,
            &["list", "--milestone", "Lighting", "--status", "all"]
        )),
        vec!["T-003", "T-005"]
    );
    assert_refused(&p, &["list", "--milestone", "T-006"], "BAD_VALUE");
    assert_refused(&p, &["list", "--milestone", "T-999"], "NOT_FOUND");
}

#[test]
fn list_kind_filters_by_kind_with_a_comma_separated_list_and_refuses_an_unknown_kind() {
    let p = proj(&tree_fixture());
    assert_eq!(
        listed_ids(&run_json(
            &p,
            &["list", "--kind", "milestone", "--status", "all"]
        )),
        vec!["T-001", "T-002"]
    );
    assert_eq!(
        listed_ids(&run_json(&p, &["list", "--kind", "question"])),
        vec!["T-008"]
    );
    assert_eq!(
        listed_ids(&run_json(&p, &["list", "--kind", "IDEA"])),
        vec!["T-009"]
    );
    assert_eq!(
        listed_ids(&run_json(&p, &["list", "--kind", "task"])),
        vec!["T-004", "T-006"]
    );
    assert_eq!(
        listed_ids(&run_json(&p, &["list", "--kind", "task,milestone"])),
        vec!["T-001", "T-002", "T-004", "T-006"]
    );
    assert_refused(&p, &["list", "--kind", "epic"], "BAD_VALUE");
}

#[test]
fn summary_lists_top_level_milestones_that_are_not_finished_with_their_progress() {
    let p = proj(&tree_fixture());
    let out = run(&p, &["summary"]);
    assert_eq!(out.status.code(), Some(0));
    assert!(
        stdout_text(&out)
            .contains("milestones (1):\n  T-001 [P1] · Develop the renderer · 1/2 done, open\n"),
        "{}",
        stdout_text(&out)
    );

    let body = format!(
        "{FIXTURE}## Now\n\n\
### T-011 · Open top\n- status: open\n- owner: —\n- priority: P1 · type: milestone\n- goal: a\n\n\
### T-012 · Blocked top\n- status: blocked\n- owner: —\n- priority: P1 · type: milestone\n- goal: b\n\n\
### T-013 · Done top\n- status: done\n- owner: —\n- priority: P1 · type: milestone\n- goal: c\n\n\
### T-014 · Dropped top\n- status: dropped\n- owner: —\n- priority: P1 · type: milestone\n- goal: d\n\n\
### T-015 · Open top with a done task\n- status: open\n- owner: —\n- priority: P1 · type: milestone\n- goal: e\n\n\
### T-016 · Done task below\n- status: done\n- owner: —\n- priority: P1\n- milestone: T-015\n"
    );
    let p = proj(&body);
    let data = run_json(&p, &["summary"]);
    let ids: Vec<&str> = data["milestones"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec!["T-011", "T-012", "T-015"]);
    assert_eq!(data["milestones"][2]["progress"]["done"], 1);
    assert_eq!(data["milestones"][2]["progress"]["total"], 1);
}

#[test]
fn summary_with_sixty_milestones_and_a_full_file_stays_within_40_lines() {
    let mut content = format!("{FIXTURE}## Tasks\n\n");
    for i in 1..=60 {
        content.push_str(&format!(
            "### T-{i:03} · Milestone {i}\n- status: open\n- owner: —\n- priority: P1 · type: milestone\n- goal: goal {i}\n\n"
        ));
    }
    for i in 61..=120 {
        let extra = match i % 3 {
            0 => "- owner: alice\n- claimed: 2026-11-15T18:00+01:00\n",
            1 => "- note (2026-11-15, agent-1): blocked — waiting\n",
            _ => "",
        };
        let status = match i % 3 {
            0 => "claimed",
            1 => "blocked",
            _ => "open",
        };
        content.push_str(&format!(
            "### T-{i:03} · Task {i}\n- status: {status}\n- priority: P2\n- milestone: T-001\n{extra}\n"
        ));
    }
    for i in 121..=130 {
        content.push_str(&format!(
            "### T-{i:03} · Question {i}\n- status: open\n- owner: —\n- priority: P2 · type: question\n\n"
        ));
    }
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("TODO.md"), content).unwrap();
    let out = run_todo(dir.path(), dir.path(), &["summary"], &[]).unwrap();
    assert_eq!(out.status.code(), Some(0));
    let text = stdout_text(&out);
    assert!(
        text.lines().count() <= 40,
        "summary has {} lines:\n{text}",
        text.lines().count()
    );
    assert!(text.contains("milestones (60):"), "{text}");
    assert!(text.contains("... and 55 more milestones"), "{text}");
}
