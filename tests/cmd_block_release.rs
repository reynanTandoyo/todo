//! CLI tests for `todo block --release` (T-311, GitHub issue 11; R-WRITE-5, R-SCOPE-1): a task
//! postponed on purpose gives its claim back in the same write, so it holds no files. Every
//! fixture is invented and written into a temporary folder.

// The helpers panic when a command or a file is wrong, which is how a test fails, as in the other
// test files (AGENTS.md "Test rules").
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;

use std::fs;
use std::process::Output;

use chrono::Local;
use tempfile::TempDir;

use common::{parse_json, run_todo, setup_proj, stderr_text, stdout_text};

const MARKER: &str = "<!-- TEST FIXTURE: invented data, not a real task list -->";

/// A claim time of now, written as `todo claim` writes it (R-IO-6): the claim is fresh.
fn fresh_claim() -> String {
    Local::now().format("%Y-%m-%dT%H:%M%:z").to_string()
}

/// One task block. `owner` is `—` for an open task. `claimed` and `files` are written when given.
fn block(
    id: u32,
    title: &str,
    status: &str,
    owner: &str,
    priority: &str,
    claimed: Option<&str>,
    files: Option<&str>,
) -> String {
    // Every task has a level (R-LEVEL-1): `next` hands out only leveled tasks, and these tests are
    // about files, not levels.
    let mut text = format!(
        "### T-{id:03} · {title}\n- status: {status}\n- owner: {owner}\n- priority: {priority} · difficulty: 2\n"
    );
    if let Some(claimed) = claimed {
        text.push_str(&format!("- claimed: {claimed}\n"));
    }
    if let Some(files) = files {
        text.push_str(&format!("- files: {files}\n"));
    }
    text.push('\n');
    text
}

/// A TODO.md with the marker, one section and the given task blocks.
fn body(blocks: &[String]) -> String {
    format!("{MARKER}\n## Queue\n\n{}", blocks.concat())
}

/// Runs `todo` with `args` in the project of `home` and `work`.
fn run(home: &std::path::Path, work: &std::path::Path, args: &[&str]) -> Output {
    run_todo(home, work, args, &[]).expect("run todo")
}

/// The lines of the task block `id`, from its heading up to the next heading.
fn task_lines(text: &str, id: &str) -> Vec<String> {
    let heading = format!("### {id} ");
    let mut lines = Vec::new();
    let mut inside = false;
    for line in text.lines().map(|l| l.trim_end_matches('\r')) {
        if line.starts_with('#') {
            inside = line.starts_with(&heading);
            continue;
        }
        if inside {
            lines.push(line.to_string());
        }
    }
    lines
}

/// Whether the task block holds a `- claimed:` line.
fn has_claim(lines: &[String]) -> bool {
    lines.iter().any(|l| l.starts_with("- claimed:"))
}

#[test]
fn block_release_gives_the_claim_back_so_the_task_holds_no_files() {
    let tmp = TempDir::new().unwrap();
    let claimed = fresh_claim();
    let (home, work, todo_file) = setup_proj(
        &tmp,
        &body(&[
            block(
                1,
                "Postponed",
                "claimed",
                "alice",
                "P1",
                Some(&claimed),
                Some("src/a.rs"),
            ),
            block(2, "Next", "open", "—", "P0", None, Some("src/a.rs")),
        ]),
    );

    let out = run(
        &home,
        &work,
        &[
            "--agent",
            "alice",
            "block",
            "T-001",
            "--release",
            "--note",
            "postponed",
        ],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));

    let text = fs::read_to_string(&todo_file).unwrap();
    let t1 = task_lines(&text, "T-001");
    assert!(t1.iter().any(|l| l == "- status: blocked"), "{t1:?}");
    assert!(t1.iter().any(|l| l == "- owner: —"), "{t1:?}");
    assert!(!has_claim(&t1), "{t1:?}");
    assert!(
        t1.iter()
            .any(|l| l.starts_with("- note") && l.ends_with("blocked \u{2014} postponed")),
        "{t1:?}"
    );

    // T-001 holds no files now, so bob can claim T-002, which lists the same file.
    let claim = run(&home, &work, &["--agent", "bob", "claim", "T-002"]);
    assert!(claim.status.success(), "stderr: {}", stderr_text(&claim));
}

#[test]
fn block_without_release_keeps_the_owner_and_the_claim() {
    let tmp = TempDir::new().unwrap();
    let claimed = fresh_claim();
    let (home, work, todo_file) = setup_proj(
        &tmp,
        &body(&[block(
            1,
            "Waiting",
            "claimed",
            "alice",
            "P1",
            Some(&claimed),
            Some("src/a.rs"),
        )]),
    );

    let out = run(
        &home,
        &work,
        &["--agent", "alice", "block", "T-001", "--note", "waiting"],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));

    let text = fs::read_to_string(&todo_file).unwrap();
    let t1 = task_lines(&text, "T-001");
    assert!(t1.iter().any(|l| l == "- status: blocked"), "{t1:?}");
    assert!(t1.iter().any(|l| l == "- owner: alice"), "{t1:?}");
    assert!(has_claim(&t1), "{t1:?}");
}

#[test]
fn block_release_on_another_agents_claim_needs_force_and_leaves_a_forced_note() {
    let tmp = TempDir::new().unwrap();
    let claimed = fresh_claim();
    let (home, work, todo_file) = setup_proj(
        &tmp,
        &body(&[block(
            1,
            "Postponed",
            "claimed",
            "alice",
            "P1",
            Some(&claimed),
            Some("src/a.rs"),
        )]),
    );
    let before = fs::read(&todo_file).unwrap();

    // Bob may not block alice's claimed task without --force, and the file stays as it was.
    let refused = run(
        &home,
        &work,
        &[
            "--json",
            "--agent",
            "bob",
            "block",
            "T-001",
            "--release",
            "--note",
            "x",
        ],
    );
    assert_eq!(refused.status.code(), Some(1), "{}", stdout_text(&refused));
    let json = parse_json(&refused.stdout);
    assert_eq!(json["error"]["code"], "NOT_OWNER", "{json}");
    assert_eq!(fs::read(&todo_file).unwrap(), before);

    // With --force the task is blocked, released, and the forced note names alice.
    let forced = run(
        &home,
        &work,
        &[
            "--agent",
            "bob",
            "block",
            "T-001",
            "--force",
            "--release",
            "--note",
            "x",
        ],
    );
    assert!(forced.status.success(), "stderr: {}", stderr_text(&forced));

    let text = fs::read_to_string(&todo_file).unwrap();
    let t1 = task_lines(&text, "T-001");
    assert!(t1.iter().any(|l| l == "- status: blocked"), "{t1:?}");
    assert!(t1.iter().any(|l| l == "- owner: —"), "{t1:?}");
    assert!(!has_claim(&t1), "{t1:?}");
    assert!(
        t1.iter()
            .any(|l| l.starts_with("- note") && l.ends_with("forced block (owner was alice)")),
        "{t1:?}"
    );
}

#[test]
fn block_release_on_an_open_task_without_an_owner_blocks_it() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(
        &tmp,
        &body(&[block(2, "Open", "open", "—", "P0", None, Some("src/a.rs"))]),
    );

    let out = run(
        &home,
        &work,
        &[
            "--agent",
            "bob",
            "block",
            "T-002",
            "--release",
            "--note",
            "later",
        ],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));

    let text = fs::read_to_string(&todo_file).unwrap();
    let t2 = task_lines(&text, "T-002");
    assert!(t2.iter().any(|l| l == "- status: blocked"), "{t2:?}");
    assert!(t2.iter().any(|l| l == "- owner: —"), "{t2:?}");
    assert!(!has_claim(&t2), "{t2:?}");
    assert!(
        t2.iter()
            .any(|l| l.starts_with("- note") && l.ends_with("blocked \u{2014} later")),
        "{t2:?}"
    );
}
