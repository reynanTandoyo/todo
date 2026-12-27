//! CLI tests for the places that name the tasks ready to take with the `files` field: `list --ready`,
//! `check`, `summary`, `done` and `drop` (R-SCOPE-1, R-READ-3).

// The helpers panic when a command or a file is wrong, which is how a test fails, as in the other
// test files (AGENTS.md "Test rules").
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;
#[path = "support/scope.rs"]
mod scope_support;

use common::{parse_json, setup_proj, stderr_text, stdout_text};
use scope_support::{MARKER, block, body, fresh_claim, run};
use std::process::Output;
use tempfile::TempDir;

#[test]
fn list_ready_marks_the_tasks_held_back_by_files() {
    let tmp = TempDir::new().unwrap();
    let claimed = fresh_claim();
    let (home, work, _todo) = setup_proj(
        &tmp,
        &body(&[
            block(
                1,
                "Alice shader",
                "claimed",
                "alice",
                "P1",
                Some(&claimed),
                Some("src/a.c"),
            ),
            block(2, "Open shader", "open", "—", "P1", None, Some("src/a.c")),
            block(3, "Docs", "open", "—", "P2", None, Some("docs/")),
        ]),
    );

    let text = run(&home, &work, &["list", "--ready"]);
    assert!(text.status.success(), "stderr: {}", stderr_text(&text));
    let out = stdout_text(&text);
    let shader_line = out.lines().find(|l| l.contains("T-002")).unwrap();
    assert!(
        shader_line.contains("[held back: files shared with T-001]"),
        "{out}"
    );
    let docs_line = out.lines().find(|l| l.contains("T-003")).unwrap();
    assert!(!docs_line.contains("held back"), "{out}");

    let json = run(&home, &work, &["--json", "list", "--ready"]);
    let json = parse_json(&json.stdout);
    let tasks = json["data"]["tasks"].as_array().unwrap();
    let held = tasks.iter().find(|t| t["id"] == "T-002").unwrap();
    assert_eq!(held["ready"], false);
    assert_eq!(held["files_busy"][0]["id"], "T-001");
    let docs = tasks.iter().find(|t| t["id"] == "T-003").unwrap();
    assert_eq!(docs["ready"], true);
    assert_eq!(docs["files_busy"], serde_json::json!([]));
}

#[test]
fn check_warns_about_files_entries_that_leave_the_folder() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _todo) = setup_proj(
        &tmp,
        &body(&[block(
            1,
            "Odd paths",
            "open",
            "—",
            "P1",
            None,
            Some("/etc/a.c, ../other/b.c, src/ok.c"),
        )]),
    );

    // A warning does not change the exit code (R-CHECK-1).
    let out = run(&home, &work, &["check"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let err = stderr_text(&out);
    assert!(
        err.contains("files entry \"/etc/a.c\" is absolute"),
        "{err}"
    );
    assert!(
        err.contains("files entry \"../other/b.c\" leaves the folder of TODO.md"),
        "{err}"
    );
    assert!(!err.contains("src/ok.c"), "{err}");
}

/// The IDs in `data.next_ready` of `todo --json summary`.
fn summary_next_ready_ids(home: &std::path::Path, work: &std::path::Path) -> Vec<String> {
    let out = run(home, work, &["--json", "summary"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    parse_json(&out.stdout)["data"]["next_ready"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn summary_next_ready_leaves_out_the_tasks_whose_files_another_agent_holds() {
    let tmp = TempDir::new().unwrap();
    let claimed = fresh_claim();
    let (home, work, _todo) = setup_proj(
        &tmp,
        &body(&[
            block(
                1,
                "Shader",
                "claimed",
                "alice",
                "P1",
                Some(&claimed),
                Some("src/a.c"),
            ),
            block(
                2,
                "Shader part two",
                "open",
                "—",
                "P0",
                None,
                Some("src/a.c"),
            ),
            block(3, "Docs", "open", "—", "P2", None, Some("docs/")),
        ]),
    );

    // `next` skips T-002 because alice's claim holds src/a.c, so the summary must not list it.
    let next = run(&home, &work, &["--json", "--agent", "bob", "next"]);
    assert_eq!(parse_json(&next.stdout)["data"]["task"]["id"], "T-003");
    assert_eq!(summary_next_ready_ids(&home, &work), ["T-003"]);

    let text = run(&home, &work, &["summary"]);
    assert!(text.status.success(), "stderr: {}", stderr_text(&text));
    let out = stdout_text(&text);
    assert!(out.contains("T-003"), "{out}");
    assert!(!out.contains("T-002"), "{out}");
}

#[test]
fn summary_next_ready_keeps_a_task_whose_only_holder_is_stale() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _todo) = setup_proj(
        &tmp,
        &body(&[
            // alice's claim is years old: it is stale and holds nothing (R-CLAIM-4).
            block(
                1,
                "Old claim",
                "claimed",
                "alice",
                "P2",
                Some("2020-01-01T00:00+00:00"),
                Some("src/a.c"),
            ),
            block(2, "Shader", "open", "—", "P0", None, Some("src/a.c")),
        ]),
    );

    assert_eq!(summary_next_ready_ids(&home, &work), ["T-002", "T-001"]);
}

/// `T-001` (open) and `T-002` (open, depends on `T-001`, names `dependent_files`), plus `extra`.
/// Both tasks have a level (R-LEVEL-1): `next` and the newly ready list hand out only leveled tasks,
/// and this fixture is about files, not levels.
fn finishing_body(dependent_files: &str, extra: &[String]) -> String {
    let mut blocks = format!(
        "### T-001 · First\n- status: open\n- owner: —\n- priority: P1 · difficulty: 2\n\n\
         ### T-002 · Second\n- status: open\n- owner: —\n- priority: P1 · difficulty: 2\n- depends: T-001\n- files: {dependent_files}\n\n"
    );
    blocks.push_str(&extra.concat());
    format!("{MARKER}\n<!-- todo-format: 3 -->\n## Queue\n\n{blocks}")
}

/// The `T-…` IDs in `data.newly_ready` of a `--json` write, empty when the key is left out.
fn newly_ready_ids(out: &Output) -> Vec<String> {
    parse_json(&out.stdout)["data"]["newly_ready"]
        .as_array()
        .map(|list| {
            list.iter()
                .map(|r| r["id"].as_str().unwrap().to_string())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn done_leaves_out_a_newly_ready_task_whose_files_another_agent_holds() {
    let tmp = TempDir::new().unwrap();
    let holder = block(
        3,
        "Holder",
        "claimed",
        "carol",
        "P2",
        Some(&fresh_claim()),
        Some("src/a.c"),
    );
    let (home, work, _todo) = setup_proj(&tmp, &finishing_body("src/a.c", &[holder]));

    let done = run(
        &home,
        &work,
        &["--json", "--agent", "alice", "done", "T-001"],
    );
    assert!(done.status.success(), "stderr: {}", stderr_text(&done));
    // T-002 has no dependency left, but carol's live claim holds src/a.c, so it is not newly ready.
    assert!(newly_ready_ids(&done).is_empty(), "{}", stdout_text(&done));
}

#[test]
fn done_text_names_no_now_ready_task_whose_files_another_agent_holds() {
    let tmp = TempDir::new().unwrap();
    let holder = block(
        3,
        "Holder",
        "claimed",
        "carol",
        "P2",
        Some(&fresh_claim()),
        Some("src/a.c"),
    );
    let (home, work, _todo) = setup_proj(&tmp, &finishing_body("src/a.c", &[holder]));

    let text = run(&home, &work, &["--agent", "alice", "done", "T-001"]);
    assert!(text.status.success(), "stderr: {}", stderr_text(&text));
    assert!(
        !stdout_text(&text).contains("now ready"),
        "{}",
        stdout_text(&text)
    );
}

#[test]
fn done_lists_a_newly_ready_task_when_nothing_holds_its_files() {
    let tmp = TempDir::new().unwrap();
    // carol's claim names another file, so it does not hold the dependent's src/a.c.
    let other = block(
        3,
        "Elsewhere",
        "claimed",
        "carol",
        "P2",
        Some(&fresh_claim()),
        Some("docs/x.md"),
    );
    let (home, work, _todo) = setup_proj(&tmp, &finishing_body("src/a.c", &[other]));

    let done = run(
        &home,
        &work,
        &["--json", "--agent", "alice", "done", "T-001"],
    );
    assert!(done.status.success(), "stderr: {}", stderr_text(&done));
    assert_eq!(newly_ready_ids(&done), ["T-002"]);
}

#[test]
fn done_text_names_a_now_ready_task_when_nothing_holds_its_files() {
    let tmp = TempDir::new().unwrap();
    let other = block(
        3,
        "Elsewhere",
        "claimed",
        "carol",
        "P2",
        Some(&fresh_claim()),
        Some("docs/x.md"),
    );
    let (home, work, _todo) = setup_proj(&tmp, &finishing_body("src/a.c", &[other]));

    let text = run(&home, &work, &["--agent", "alice", "done", "T-001"]);
    assert!(text.status.success(), "stderr: {}", stderr_text(&text));
    assert!(
        stdout_text(&text).contains("now ready: T-002"),
        "{}",
        stdout_text(&text)
    );
}

#[test]
fn drop_applies_the_same_file_scope_to_newly_ready_tasks() {
    let tmp = TempDir::new().unwrap();
    let holder = block(
        3,
        "Holder",
        "claimed",
        "carol",
        "P2",
        Some(&fresh_claim()),
        Some("src/a.c"),
    );
    let (home, work, _todo) = setup_proj(&tmp, &finishing_body("src/a.c", &[holder]));

    let dropped = run(
        &home,
        &work,
        &[
            "--json",
            "--agent",
            "alice",
            "drop",
            "T-001",
            "--note",
            "not needed",
        ],
    );
    assert!(
        dropped.status.success(),
        "stderr: {}",
        stderr_text(&dropped)
    );
    assert!(
        newly_ready_ids(&dropped).is_empty(),
        "{}",
        stdout_text(&dropped)
    );
}
