//! CLI tests for the entries of a milestone tree that `todo archive` leaves in place, and for finding an
//! archived tree again.

#[path = "support/archive_milestones.rs"]
mod archive_milestones_support;
mod common;

use archive_milestones_support::{archive_yes, entry, ids, in_todo, proj, run, run_json, standard};
use common::{parse_json, stdout_text};

#[test]
fn entry_whose_milestone_chain_is_broken_stays_and_says_so() {
    let p = proj(&[
        entry(
            "T-001",
            "Old milestone",
            "done",
            "milestone",
            "",
            "2026-10-01",
            "Now",
        ),
        entry(
            "T-002",
            "Orphan",
            "done",
            "task",
            "T-099",
            "2026-10-02",
            "Now",
        ),
    ]);

    let json = parse_json(&archive_yes(&p, &[]).stdout);
    assert_eq!(ids(&json["data"]["tasks"]), ["T-001"]);
    let kept = json["data"]["kept_back"].as_array().unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0]["id"], "T-002");
    assert!(
        kept[0]["reason"]
            .as_str()
            .unwrap()
            .contains("does not reach a top-level milestone"),
        "{}",
        kept[0]["reason"]
    );
    assert!(in_todo(&p, "T-002"));
}

#[test]
fn task_that_entries_name_as_their_milestone_stays() {
    // T-001 is a task, not a milestone, yet T-002 names it. Moving T-001 would leave T-002 pointing
    // at an archived entry, so T-001 stays and T-002 (whose chain is broken) stays too.
    let p = proj(&[
        entry(
            "T-001",
            "Damaged parent",
            "done",
            "task",
            "",
            "2026-10-01",
            "Now",
        ),
        entry(
            "T-002",
            "Child",
            "done",
            "task",
            "T-001",
            "2026-10-02",
            "Now",
        ),
        entry(
            "T-003",
            "Unrelated cleanup",
            "done",
            "task",
            "",
            "2026-10-03",
            "Now",
        ),
    ]);

    let json = parse_json(&archive_yes(&p, &[]).stdout);
    assert_eq!(ids(&json["data"]["tasks"]), ["T-003"]);
    assert_eq!(ids(&json["data"]["kept_back"]), ["T-001", "T-002"]);
    assert!(in_todo(&p, "T-001"));
    assert!(in_todo(&p, "T-002"));
}

#[test]
fn entry_outside_the_tree_that_names_a_member_keeps_the_tree() {
    // T-003 is a task under T-001, so it belongs to the tree. T-004 names that task as its
    // milestone, which a milestone chain cannot reach: it stays, and the tree would leave it
    // pointing at an archived entry, so the whole tree stays too.
    let p = proj(&[
        entry(
            "T-001",
            "Develop the renderer",
            "done",
            "milestone",
            "",
            "2026-10-01",
            "Now",
        ),
        entry(
            "T-002",
            "Lighting",
            "done",
            "task",
            "T-001",
            "2026-10-02",
            "Now",
        ),
        entry(
            "T-003",
            "C shader",
            "done",
            "task",
            "T-001",
            "2026-10-03",
            "Now",
        ),
        entry(
            "T-004",
            "GPU compiler",
            "done",
            "task",
            "T-003",
            "2026-10-04",
            "Now",
        ),
    ]);

    let json = parse_json(&archive_yes(&p, &[]).stdout);
    assert_eq!(json["data"]["count"], 0);
    assert_eq!(
        ids(&json["data"]["kept_back"]),
        ["T-001", "T-002", "T-003", "T-004"]
    );
    let kept = json["data"]["kept_back"].as_array().unwrap();
    assert_eq!(
        kept[2]["reason"],
        "T-004 still names T-003 as its milestone"
    );
    assert!(in_todo(&p, "T-001"));
    assert!(in_todo(&p, "T-004"));
}

#[test]
fn archived_tree_is_found_by_show_and_list_archive() {
    let p = proj(&standard(["done", "done", "done", "done"]));
    archive_yes(&p, &[]);

    // show finds an archived entry with its milestone chain (top down, R-MILE-4) and its children.
    let leaf = parse_json(&run_json(&p, &["show", "T-003"]).stdout);
    assert_eq!(leaf["data"]["archived"], true);
    assert_eq!(leaf["data"]["milestones"][0]["id"], "T-001");
    assert_eq!(leaf["data"]["milestones"][0]["status"], "done");
    assert_eq!(leaf["data"]["milestones"][1]["id"], "T-002");
    assert_eq!(
        leaf["data"]["milestones"][1]["goal"],
        "the test scene renders with lighting"
    );

    let root = parse_json(&run_json(&p, &["show", "T-001"]).stdout);
    assert_eq!(root["data"]["archived"], true);
    assert_eq!(ids(&root["data"]["children"]), ["T-002", "T-004"]);

    let plain = run(&p, &["show", "T-004"]);
    assert_eq!(plain.status.code(), Some(0));
    assert!(stdout_text(&plain).contains("### T-004 · GPU compiler"));

    // list --archive finds every member of the tree.
    let listed = parse_json(&run_json(&p, &["list", "--archive"]).stdout);
    let found = ids(&listed["data"]["tasks"]);
    for id in ["T-001", "T-002", "T-003", "T-004", "T-005"] {
        assert!(found.contains(&id), "{id} not listed from the archive");
    }

    // With the whole tree archived, the file still passes check.
    let check = run(&p, &["check"]);
    assert_eq!(
        check.status.code(),
        Some(0),
        "check: {}",
        stdout_text(&check)
    );
}
