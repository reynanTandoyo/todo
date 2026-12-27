//! CLI integration tests for `archive` and milestone trees (T-103; R-ARCH-1, R-ARCH-2): a tree
//! moves whole or not at all, `--older-than` measures the top-level milestone, the preview and the
//! result say how many finished entries were kept back and why, and an archived tree is found again
//! by `show` and `list --archive`. Every fixture is invented.

#[path = "support/archive_milestones.rs"]
mod archive_milestones_support;
mod common;

use archive_milestones_support::{
    Proj, archive_yes, entry, ids, in_todo, proj, run, run_json, standard,
};
use common::{parse_json, stdout_text};
use std::fs;

/// The text of TODO-archive.md, or an empty string when it does not exist yet.
fn archive_text(p: &Proj) -> String {
    fs::read_to_string(p.work.join("TODO-archive.md")).unwrap_or_default()
}

/// Whether TODO-archive.md holds the entry `id` as a heading.
fn in_archive(p: &Proj, id: &str) -> bool {
    let heading = format!("### {id} · ");
    archive_text(p)
        .lines()
        .any(|l| l.starts_with(heading.as_str()))
}

#[test]
fn finished_tree_moves_whole_in_one_step() {
    let p = proj(&standard(["done", "done", "done", "done"]));

    let json = parse_json(&archive_yes(&p, &[]).stdout);
    assert_eq!(json["data"]["applied"], true);
    assert_eq!(json["data"]["count"], 5);
    assert_eq!(
        ids(&json["data"]["tasks"]),
        ["T-001", "T-002", "T-003", "T-004", "T-005"]
    );
    assert_eq!(json["data"]["kept_back"], serde_json::json!([]));

    // Every member left TODO.md in the same run and is in the archive, under its own section.
    for id in ["T-001", "T-002", "T-003", "T-004", "T-005"] {
        assert!(!in_todo(&p, id), "{id} still in TODO.md");
        assert!(in_archive(&p, id), "{id} missing from the archive");
    }
    assert!(in_todo(&p, "T-006"), "the open entry must stay");
    let archive = archive_text(&p);
    let later = archive.find("## Later").expect("Later section in archive");
    assert!(archive[later..].contains("### T-004 · GPU compiler"));
    assert!(archive[..later].contains("### T-003 · C shader"));
}

#[test]
fn dropped_tree_is_finished_too() {
    let p = proj(&standard(["dropped", "dropped", "done", "dropped"]));

    let json = parse_json(&archive_yes(&p, &[]).stdout);
    assert_eq!(json["data"]["count"], 5);
    assert!(!in_todo(&p, "T-001"));
    assert!(!in_todo(&p, "T-004"));
}

#[test]
fn open_top_level_milestone_keeps_its_finished_entries_and_says_why() {
    let p = proj(&standard(["open", "done", "done", "done"]));

    // The preview names what would move and what stays, with the reason, and changes nothing.
    let preview = run(&p, &["archive", "--agent", "coordinator"]);
    assert_eq!(preview.status.code(), Some(0));
    let text = stdout_text(&preview);
    assert!(
        text.contains("would archive 1 task(s) to TODO-archive.md:"),
        "{text}"
    );
    assert!(text.contains("T-005 [done] · Unrelated cleanup"), "{text}");
    assert!(
        text.contains("kept back 3 finished entries in TODO.md:"),
        "{text}"
    );
    assert!(
        text.contains("T-002 [done] · Lighting — milestone T-001 is still open"),
        "{text}"
    );
    assert!(text.contains("T-004 [done] · GPU compiler — milestone T-001 is still open"));
    assert!(text.contains("pass --yes"), "{text}");
    assert!(!p.work.join("TODO-archive.md").exists());

    let json = parse_json(&run_json(&p, &["archive", "--agent", "coordinator"]).stdout);
    assert_eq!(json["data"]["applied"], false);
    assert_eq!(json["data"]["count"], 1);
    let kept = json["data"]["kept_back"].as_array().unwrap();
    assert_eq!(ids(&json["data"]["kept_back"]), ["T-002", "T-003", "T-004"]);
    assert_eq!(kept[0]["status"], "done");
    assert_eq!(kept[0]["section"], "Now");
    assert_eq!(kept[0]["reason"], "milestone T-001 is still open");

    // The real run says the same in text, then moves only T-005.
    let applied = run(&p, &["archive", "--yes", "--agent", "coordinator"]);
    assert_eq!(applied.status.code(), Some(0));
    let text = stdout_text(&applied);
    assert!(
        text.contains("archived 1 task(s) to TODO-archive.md"),
        "{text}"
    );
    assert!(
        text.contains("kept back 3 finished entries in TODO.md:"),
        "{text}"
    );
    assert!(!in_archive(&p, "T-002"));
    assert!(in_archive(&p, "T-005"));

    // Every milestone still in TODO.md keeps all its entries: the children are all there.
    for id in ["T-001", "T-002", "T-003", "T-004"] {
        assert!(in_todo(&p, id), "{id} must stay in TODO.md");
    }
    let root = parse_json(&run_json(&p, &["show", "T-001"]).stdout);
    assert_eq!(root["data"]["archived"], false);
    assert_eq!(ids(&root["data"]["children"]), ["T-002", "T-004"]);
    let sub = parse_json(&run_json(&p, &["show", "T-002"]).stdout);
    assert_eq!(ids(&sub["data"]["children"]), ["T-003"]);
}

#[test]
fn done_top_level_milestone_with_open_entries_keeps_the_whole_tree() {
    // A milestone closed with --force keeps its open work in TODO.md.
    let p = proj(&standard(["done", "done", "open", "done"]));

    let json = parse_json(&archive_yes(&p, &[]).stdout);
    assert_eq!(json["data"]["count"], 1);
    assert_eq!(ids(&json["data"]["tasks"]), ["T-005"]);
    let kept = json["data"]["kept_back"].as_array().unwrap();
    assert_eq!(ids(&json["data"]["kept_back"]), ["T-001", "T-002", "T-004"]);
    assert_eq!(
        kept[0]["reason"],
        "milestone T-001 has 1 unfinished entry below it"
    );
    for id in ["T-001", "T-002", "T-003", "T-004"] {
        assert!(in_todo(&p, id), "{id} must stay in TODO.md");
    }
    assert!(!in_archive(&p, "T-003"));
}

#[test]
fn blocked_entry_keeps_its_tree_like_an_open_one() {
    let p = proj(&standard(["done", "done", "blocked", "done"]));

    let json = parse_json(&archive_yes(&p, &[]).stdout);
    assert_eq!(json["data"]["count"], 1);
    assert_eq!(ids(&json["data"]["kept_back"]), ["T-001", "T-002", "T-004"]);
    assert!(in_todo(&p, "T-003"));
}

#[test]
fn older_than_measures_the_top_level_milestone() {
    // The milestone is recent (3 days) and its children are old: nothing in the tree moves, and the
    // old standalone entry does. The tree is held by its age, so it is not reported as kept back.
    let recent_root = proj(&[
        entry(
            "T-001",
            "Develop the renderer",
            "done",
            "milestone",
            "",
            "2026-11-15",
            "Now",
        ),
        entry(
            "T-002",
            "Lighting",
            "done",
            "task",
            "T-001",
            "2026-10-01",
            "Now",
        ),
        entry(
            "T-005",
            "Unrelated cleanup",
            "done",
            "task",
            "",
            "2026-10-05",
            "Now",
        ),
    ]);
    let json = parse_json(&archive_yes(&recent_root, &["--older-than", "10"]).stdout);
    assert_eq!(ids(&json["data"]["tasks"]), ["T-005"]);
    assert_eq!(json["data"]["kept_back"], serde_json::json!([]));
    assert!(in_todo(&recent_root, "T-001"));
    assert!(in_todo(&recent_root, "T-002"));

    // The milestone is old (48 days) and a child is recent (3 days): the whole tree moves, and the
    // recent standalone entry stays.
    let old_root = proj(&[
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
            "2026-11-15",
            "Now",
        ),
        entry(
            "T-003",
            "Recent cleanup",
            "done",
            "task",
            "",
            "2026-11-15",
            "Now",
        ),
    ]);
    let json = parse_json(&archive_yes(&old_root, &["--older-than", "10"]).stdout);
    assert_eq!(ids(&json["data"]["tasks"]), ["T-001", "T-002"]);
    assert!(in_todo(&old_root, "T-003"));
}
