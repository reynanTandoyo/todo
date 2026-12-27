//! CLI tests for file scopes (R-SCOPE-1, R-READ-3, R-CLAIM-2, TEST-5): `next` and `next --claim`
//! with the `files` field, and which claims hold files. Every fixture is invented and written into a
//! temporary folder.

// The helpers panic when a command or a file is wrong, which is how a test fails, as in the other
// test files (AGENTS.md "Test rules").
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;
#[path = "support/scope.rs"]
mod scope_support;

use chrono::Local;
use common::{parse_json, run_parallel_todos, setup_proj, stderr_text, stdout_text};
use scope_support::{block, body, fresh_claim, run};
use std::collections::HashSet;
use std::fs;
use tempfile::TempDir;
use todo::doc::{Document, Status};
use todo::ops::scope::{parse_files, scopes_overlap};

#[test]
fn next_hands_out_no_task_whose_files_another_agent_holds() {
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
                Some("src/shader.c"),
            ),
            block(
                2,
                "Shader tests",
                "open",
                "—",
                "P0",
                None,
                Some("src/shader.c, tests/shader_test.c"),
            ),
            block(3, "Docs", "open", "—", "P2", None, Some("docs/")),
        ]),
    );

    let out = run(&home, &work, &["--json", "--agent", "bob", "next"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["data"]["task"]["id"], "T-003", "{json}");
    assert_eq!(json["data"]["claimed"], false);
}

#[test]
fn next_claim_passes_over_files_held_by_others_in_turn() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(
        &tmp,
        &body(&[
            block(1, "Shader", "open", "—", "P0", None, Some("src/a.c")),
            block(
                2,
                "Shader part two",
                "open",
                "—",
                "P1",
                None,
                Some("src/a.c"),
            ),
            block(3, "Loader", "open", "—", "P2", None, Some("src/b.c")),
        ]),
    );

    let first = run(
        &home,
        &work,
        &["--json", "--agent", "alice", "next", "--claim"],
    );
    assert_eq!(parse_json(&first.stdout)["data"]["task"]["id"], "T-001");

    // T-002 shares src/a.c with alice's T-001, so bob gets T-003.
    let second = run(
        &home,
        &work,
        &["--json", "--agent", "bob", "next", "--claim"],
    );
    assert!(second.status.success(), "stderr: {}", stderr_text(&second));
    assert_eq!(parse_json(&second.stdout)["data"]["task"]["id"], "T-003");

    // Nothing else is free: T-002 still waits for src/a.c.
    let third = run(
        &home,
        &work,
        &["--json", "--agent", "carol", "next", "--claim"],
    );
    assert!(third.status.success(), "stderr: {}", stderr_text(&third));
    assert!(parse_json(&third.stdout)["data"]["task"].is_null());

    let doc = Document::parse_bytes(&fs::read(&todo_file).unwrap()).unwrap();
    let held: Vec<&str> = doc
        .tasks
        .iter()
        .filter(|t| t.status == Status::Claimed)
        .map(|t| t.title.as_str())
        .collect();
    assert_eq!(held, ["Shader", "Loader"]);
}

#[test]
fn own_claims_do_not_hold_back_the_same_agent() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _todo) = setup_proj(
        &tmp,
        &body(&[
            block(1, "Shader", "open", "—", "P0", None, Some("src/a.c")),
            block(
                2,
                "Shader part two",
                "open",
                "—",
                "P1",
                None,
                Some("src/a.c"),
            ),
        ]),
    );

    let first = run(&home, &work, &["--agent", "alice", "claim", "T-001"]);
    assert!(first.status.success(), "stderr: {}", stderr_text(&first));
    // alice's own claim on T-001 does not refuse her second claim on the same file.
    let second = run(&home, &work, &["--agent", "alice", "claim", "T-002"]);
    assert!(second.status.success(), "stderr: {}", stderr_text(&second));
    // Refreshing her claim on T-001 takes no new files, so it is not refused either.
    let refresh = run(&home, &work, &["--agent", "alice", "claim", "T-001"]);
    assert!(
        refresh.status.success(),
        "stderr: {}",
        stderr_text(&refresh)
    );
}

#[test]
fn tasks_without_files_are_handed_out_as_before() {
    let tmp = TempDir::new().unwrap();
    let claimed = fresh_claim();
    let (home, work, _todo) = setup_proj(
        &tmp,
        &body(&[
            block(1, "Held", "claimed", "alice", "P0", Some(&claimed), None),
            block(2, "Free one", "open", "—", "P1", None, None),
            block(3, "Free two", "open", "—", "P1", None, None),
        ]),
    );

    let out = run(
        &home,
        &work,
        &["--json", "--agent", "bob", "next", "--claim"],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    assert_eq!(parse_json(&out.stdout)["data"]["task"]["id"], "T-002");
}

#[test]
fn a_stale_claim_holds_no_files() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _todo) = setup_proj(
        &tmp,
        &body(&[
            // alice's claim is years old, so it is stale (R-CLAIM-4) and holds nothing.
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

    let out = run(
        &home,
        &work,
        &["--json", "--agent", "bob", "next", "--claim"],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    assert_eq!(parse_json(&out.stdout)["data"]["task"]["id"], "T-002");
}

#[test]
fn a_blocked_task_with_a_fresh_claim_holds_its_files() {
    let tmp = TempDir::new().unwrap();
    let claimed = fresh_claim();
    let (home, work, _todo) = setup_proj(
        &tmp,
        &body(&[
            block(
                1,
                "Blocked shader",
                "blocked",
                "alice",
                "P1",
                Some(&claimed),
                Some("src/a.c"),
            ),
            block(2, "Shader", "open", "—", "P0", None, Some("src/a.c")),
        ]),
    );

    // alice still owns the blocked T-001 and may have uncommitted edits, so T-002 is held back.
    let out = run(&home, &work, &["--json", "--agent", "bob", "next"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    assert!(parse_json(&out.stdout)["data"]["task"].is_null());
}

#[test]
fn a_blocked_task_with_a_stale_claim_holds_no_files() {
    let tmp = TempDir::new().unwrap();
    // alice's claim is 25 hours old, past the 24 hours of claim_ttl_hours, so it is stale and the
    // blocked task holds nothing (R-CLAIM-4).
    let stale = (Local::now() - chrono::Duration::hours(25))
        .format("%Y-%m-%dT%H:%M%:z")
        .to_string();
    let (home, work, todo_file) = setup_proj(
        &tmp,
        &body(&[
            block(
                1,
                "Blocked shader",
                "blocked",
                "alice",
                "P1",
                Some(&stale),
                Some("src/a.rs"),
            ),
            block(2, "Shader", "open", "—", "P0", None, Some("src/a.rs")),
        ]),
    );

    let out = run(&home, &work, &["--agent", "bob", "claim", "T-002"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let doc = Document::parse_bytes(&fs::read(&todo_file).unwrap()).unwrap();
    let t2 = doc.tasks.iter().find(|t| t.title == "Shader").unwrap();
    assert_eq!(t2.status, Status::Claimed);
    assert_eq!(t2.owner.as_deref(), Some("bob"));
}

#[test]
fn a_blocked_task_without_an_owner_holds_no_files() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _todo) = setup_proj(
        &tmp,
        &body(&[
            block(
                1,
                "Blocked shader",
                "blocked",
                "—",
                "P1",
                None,
                Some("src/a.rs"),
            ),
            block(2, "Shader", "open", "—", "P0", None, Some("src/a.rs")),
        ]),
    );

    let out = run(&home, &work, &["--agent", "bob", "claim", "T-002"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
}

#[test]
fn a_blocked_task_without_an_owner_holds_no_files_even_with_a_fresh_claim_time() {
    let tmp = TempDir::new().unwrap();
    let claimed = fresh_claim();
    // The claim time is fresh, so only the missing owner keeps the task from holding its files.
    let (home, work, _todo) = setup_proj(
        &tmp,
        &body(&[
            block(
                1,
                "Blocked shader",
                "blocked",
                "—",
                "P1",
                Some(&claimed),
                Some("src/a.rs"),
            ),
            block(2, "Shader", "open", "—", "P0", None, Some("src/a.rs")),
        ]),
    );

    let out = run(&home, &work, &["--agent", "bob", "claim", "T-002"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
}

#[test]
fn ten_parallel_next_claim_with_pairwise_shared_files_hands_out_one_task() {
    let tmp = TempDir::new().unwrap();
    let blocks: Vec<String> = (1..=10)
        .map(|i| {
            block(
                i,
                &format!("Shared item {i}"),
                "open",
                "—",
                "P1",
                None,
                Some("shared/x.c"),
            )
        })
        .collect();
    let (home, work, todo_file) = setup_proj(&tmp, &body(&blocks));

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

    let mut handed_out = 0;
    for (i, out) in outputs.iter().enumerate() {
        assert!(
            out.status.success(),
            "worker-{i:02} failed ({:?}): stdout={} stderr={}",
            out.status.code(),
            stdout_text(out),
            stderr_text(out)
        );
        if !parse_json(&out.stdout)["data"]["task"].is_null() {
            handed_out += 1;
        }
    }
    assert_eq!(
        handed_out, 1,
        "every other task shares src/x.c with the claimed one"
    );

    let doc = Document::parse_bytes(&fs::read(&todo_file).unwrap()).unwrap();
    let claimed = doc
        .tasks
        .iter()
        .filter(|t| t.status == Status::Claimed)
        .count();
    assert_eq!(claimed, 1);
}

#[test]
fn ten_parallel_next_claim_hands_out_tasks_that_never_overlap() {
    let tmp = TempDir::new().unwrap();
    // Four groups of tasks, one file scope per group. A folder pattern is one of the groups.
    let groups = ["g1/a.c", "g2/b.c", "g3/c.c", "g4/*.c"];
    let mut blocks = Vec::new();
    let mut id = 0;
    for files in groups {
        for _ in 0..4 {
            id += 1;
            blocks.push(block(
                id,
                &format!("Item {id}"),
                "open",
                "—",
                "P1",
                None,
                Some(files),
            ));
        }
    }
    let (home, work, todo_file) = setup_proj(&tmp, &body(&blocks));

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
    for (i, out) in outputs.iter().enumerate() {
        assert!(
            out.status.success(),
            "worker-{i:02} failed ({:?}): stderr={}",
            out.status.code(),
            stderr_text(out)
        );
    }

    let doc = Document::parse_bytes(&fs::read(&todo_file).unwrap()).unwrap();
    let claimed: Vec<&str> = doc
        .tasks
        .iter()
        .filter(|t| t.status == Status::Claimed)
        .map(|t| t.files.as_deref().unwrap())
        .collect();
    // Each group yields exactly one claim: the four groups never share a file.
    let distinct: HashSet<&str> = claimed.iter().copied().collect();
    assert_eq!(
        claimed.len(),
        groups.len(),
        "one task per group: {claimed:?}"
    );
    assert_eq!(distinct.len(), groups.len(), "{claimed:?}");
    for (i, a) in claimed.iter().enumerate() {
        for b in &claimed[i + 1..] {
            assert!(
                !scopes_overlap(&parse_files(a), &parse_files(b)),
                "{a} and {b} were both handed out"
            );
        }
    }
}
