//! CLI tests for a `done` that runs no check: `verify = false`, checks in waves, `--no-verify` and
//! `--defer-verify` (R-VERIFY-1, R-WRITE-8).

mod common;
#[path = "support/verify.rs"]
mod verify_support;

use common::{parse_json, read_text, run_todo, setup_proj, stderr_text, stdout_text, write_toml};
use tempfile::TempDir;
use verify_support::{
    NOW, block, claimed_with_verify, fail_check, file, marker_check, pass_check, todo,
    without_stamps,
};

#[test]
fn verify_false_finishes_done_without_running_or_recording_a_check() {
    let tmp = TempDir::new().unwrap();
    let verify = format!("verify: {}", fail_check("would fail"));
    let body = claimed_with_verify(&fail_check("would fail"));
    let (home, work, todo_file) = setup_proj(&tmp, &body);
    write_toml(&work, "verify = false\n");

    // The check would fail, so a success shows that nothing ran.
    let out = todo(&home, &work, &["done", "T-001", "--agent", "alice"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));

    assert_eq!(
        without_stamps(&read_text(&todo_file)),
        file(&[block(
            "T-001",
            "Build the parser",
            &[
                "status: done",
                "owner: alice",
                "priority: P1 · difficulty: 2",
                &verify,
                "note (2026-11-15, alice): added",
                "note (2026-11-15, alice): done",
            ],
        )])
    );
}

#[test]
fn verify_when_wave_makes_done_run_nothing_and_leave_verified_out() {
    let tmp = TempDir::new().unwrap();
    let body = claimed_with_verify(&fail_check("checked later"));
    let (home, work, todo_file) = setup_proj(&tmp, &body);
    write_toml(&work, "verify_when = \"wave\"\n");

    let out = todo(&home, &work, &["done", "T-001", "--agent", "alice"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));

    let text = without_stamps(&read_text(&todo_file));
    assert!(text.contains("- status: done\n"), "{text}");
    assert!(!text.contains("verified:"), "{text}");
    assert!(!text.contains("attempts:"), "{text}");
}

#[test]
fn no_verify_needs_force_and_then_leaves_a_forced_note() {
    let tmp = TempDir::new().unwrap();
    let body = claimed_with_verify(&fail_check("would fail"));
    let (home, work, todo_file) = setup_proj(&tmp, &body);

    let out = todo(
        &home,
        &work,
        &["done", "T-001", "--agent", "alice", "--no-verify"],
    );
    assert_eq!(out.status.code(), Some(2), "stderr: {}", stderr_text(&out));
    assert!(
        stderr_text(&out).contains("needs --force"),
        "{}",
        stderr_text(&out)
    );
    assert_eq!(
        read_text(&todo_file),
        body,
        "a refused done changes nothing"
    );

    let out = todo(
        &home,
        &work,
        &[
            "done",
            "T-001",
            "--agent",
            "alice",
            "--force",
            "--no-verify",
        ],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let text = without_stamps(&read_text(&todo_file));
    assert!(text.contains("- status: done\n"), "{text}");
    assert!(!text.contains("verified:"), "{text}");
    assert!(
        text.contains("- note (2026-11-15, alice): forced done without verify\n"),
        "{text}"
    );
}

#[test]
fn defer_verify_finishes_without_force_and_the_wave_check_runs_it_later() {
    let tmp = TempDir::new().unwrap();
    let body = claimed_with_verify(&marker_check("ran.txt"));
    let (home, work, todo_file) = setup_proj(&tmp, &body);

    let out = todo(
        &home,
        &work,
        &["done", "T-001", "--agent", "alice", "--defer-verify"],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    assert!(
        stdout_text(&out).contains("verify: deferred (todo verify --wave runs it)"),
        "{}",
        stdout_text(&out)
    );
    assert!(!work.join("ran.txt").exists(), "the check ran");
    let text = without_stamps(&read_text(&todo_file));
    assert!(text.contains("- status: done\n"), "{text}");
    assert!(!text.contains("verified:"), "{text}");
    assert!(
        text.contains("- note (2026-11-15, alice): verify deferred\n"),
        "{text}"
    );
    assert!(!text.contains("forced"), "{text}");

    // The check is still owed, so the wave check runs it and records the pass.
    let out = todo(&home, &work, &["verify", "--wave", "--agent", "alice"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    assert!(work.join("ran.txt").exists(), "the wave check did not run");
    let text = without_stamps(&read_text(&todo_file));
    assert!(text.contains("- verified: 2026-11-15\n"), "{text}");
}

#[test]
fn todo_defer_verify_in_the_environment_defers_and_json_says_deferred() {
    let tmp = TempDir::new().unwrap();
    let body = claimed_with_verify(&marker_check("ran.txt"));
    let (home, work, _todo_file) = setup_proj(&tmp, &body);

    let out = run_todo(
        &home,
        &work,
        &["--json", "done", "T-001", "--agent", "alice"],
        &[("TODO_TEST_NOW", NOW), ("TODO_DEFER_VERIFY", "1")],
    )
    .unwrap();
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["data"]["check"], "deferred", "{json}");
    assert!(!work.join("ran.txt").exists(), "the check ran");
}

#[test]
fn defer_verify_cannot_be_combined_with_no_verify() {
    let tmp = TempDir::new().unwrap();
    let body = claimed_with_verify(pass_check());
    let (home, work, todo_file) = setup_proj(&tmp, &body);

    let out = todo(
        &home,
        &work,
        &[
            "done",
            "T-001",
            "--agent",
            "alice",
            "--defer-verify",
            "--no-verify",
        ],
    );
    assert_eq!(out.status.code(), Some(2), "stderr: {}", stderr_text(&out));
    assert_eq!(
        read_text(&todo_file),
        body,
        "a refused done changes nothing"
    );
}
