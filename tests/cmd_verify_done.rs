//! CLI tests for the check that `done` runs: what a passed, a failed and a stopped check record, and
//! when a task is given back (T-158; R-VERIFY-1, R-WRITE-4, R-WRITE-8).

mod common;
#[path = "support/verify.rs"]
mod verify_support;

use common::{read_text, setup_proj, stderr_text, write_toml};
use std::fs;
use std::path::Path;
use std::time::Instant;
use tempfile::TempDir;
use verify_support::{
    assert_json_error, block, claimed_with_verify, fail_check, file, marker_check, pass_check,
    slow_check, todo, without_stamps,
};

// ---------------------------------------------------------------------------------------------
// `done` runs the check first (mode `done`)
// ---------------------------------------------------------------------------------------------

#[test]
fn done_runs_the_check_first_and_records_verified_when_it_passes() {
    let tmp = TempDir::new().unwrap();
    let verify = format!("verify: {}", pass_check());
    let body = file(&[block(
        "T-001",
        "Build the parser",
        &[
            "status: claimed",
            "owner: alice",
            "claimed: 2026-11-15T10:00+01:00",
            "priority: P1 · difficulty: 2",
            &verify,
            "note (2026-11-15, alice): added",
        ],
    )]);
    let (home, work, todo_file) = setup_proj(&tmp, &body);

    let out = todo(
        &home,
        &work,
        &[
            "done",
            "T-001",
            "--agent",
            "alice",
            "--note",
            "all checks pass",
        ],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));

    // Done and owned by alice, claim removed, `verified` after `verify` (format §10).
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
                "verified: 2026-11-15",
                "note (2026-11-15, alice): added",
                "note (2026-11-15, alice): done — all checks pass",
            ],
        )])
    );
}

#[test]
fn done_refused_when_the_check_fails_keeps_the_task_claimed_and_counts_the_attempt() {
    let tmp = TempDir::new().unwrap();
    let verify = format!("verify: {}", fail_check("tests failed"));
    let body = claimed_with_verify(&fail_check("tests failed"));
    let (home, work, todo_file) = setup_proj(&tmp, &body);

    let out = todo(
        &home,
        &work,
        &["--json", "done", "T-001", "--agent", "alice"],
    );
    let json = assert_json_error(&out, "VERIFY_FAILED", 1);
    assert_eq!(json["error"]["task"], "T-001");
    assert_eq!(json["error"]["exit_code"], 1);
    assert_eq!(json["error"]["last_line"], "tests failed");
    assert_eq!(json["error"]["timed_out"], false);

    // The output of the check is kept in full in the state folder (R-VERIFY-1).
    let log = json["error"]["log"].as_str().unwrap();
    assert!(read_text(Path::new(log)).contains("tests failed"));

    // Still claimed by alice; one attempt; the note names the last line; not verified.
    assert_eq!(
        without_stamps(&read_text(&todo_file)),
        file(&[block(
            "T-001",
            "Build the parser",
            &[
                "status: claimed",
                "owner: alice",
                "claimed: 2026-11-15T10:00+01:00",
                "priority: P1 · difficulty: 2",
                &verify,
                "attempts: 1",
                "note (2026-11-15, alice): added",
                "note (2026-11-15, alice): verify failed — tests failed",
            ],
        )])
    );
}

#[test]
fn after_verify_attempts_failures_done_gives_the_task_back_as_stuck() {
    let tmp = TempDir::new().unwrap();
    let body = claimed_with_verify(&fail_check("tests failed"));
    let (home, work, todo_file) = setup_proj(&tmp, &body);

    // The default `verify_attempts` is 3: the first two failures leave the task claimed.
    for _ in 0..2 {
        let out = todo(&home, &work, &["done", "T-001", "--agent", "alice"]);
        assert_eq!(out.status.code(), Some(1), "stderr: {}", stderr_text(&out));
        assert!(read_text(&todo_file).contains("- status: claimed"));
    }

    let out = todo(
        &home,
        &work,
        &["--json", "done", "T-001", "--agent", "alice"],
    );
    let json = assert_json_error(&out, "VERIFY_FAILED", 1);
    assert!(
        json["error"]["message"]
            .as_str()
            .unwrap()
            .contains("given back to the planner as stuck"),
        "{json}"
    );

    let text = without_stamps(&read_text(&todo_file));
    assert!(text.contains("- status: blocked\n- owner: —\n"), "{text}");
    assert!(text.contains("- attempts: 3\n"), "{text}");
    assert!(
        text.contains("- note (2026-11-15, alice): stuck — verify failed 3 times: tests failed\n"),
        "{text}"
    );
    assert!(!text.contains("- claimed:"), "{text}");
}

#[test]
fn the_count_of_failed_checks_restarts_when_the_task_goes_back_to_work() {
    let tmp = TempDir::new().unwrap();
    let body = claimed_with_verify(&fail_check("tests failed"));
    let (home, work, todo_file) = setup_proj(&tmp, &body);
    write_toml(&work, "verify_attempts = 2\n");

    // Two failures give the task back as stuck.
    for _ in 0..2 {
        let out = todo(&home, &work, &["done", "T-001", "--agent", "alice"]);
        assert_eq!(out.status.code(), Some(1), "stderr: {}", stderr_text(&out));
    }
    assert!(read_text(&todo_file).contains("- status: blocked"));

    // Back to work: `unblock` restarts the count, so the next failure only leaves it claimed.
    let out = todo(
        &home,
        &work,
        &[
            "unblock",
            "T-001",
            "--agent",
            "planner",
            "--note",
            "try again",
        ],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let out = todo(&home, &work, &["claim", "T-001", "--agent", "alice"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));

    let out = todo(
        &home,
        &work,
        &["--json", "done", "T-001", "--agent", "alice"],
    );
    let json = assert_json_error(&out, "VERIFY_FAILED", 1);
    assert!(
        json["error"]["message"]
            .as_str()
            .unwrap()
            .contains("stays claimed"),
        "{json}"
    );
    let text = read_text(&todo_file);
    assert!(text.contains("- status: claimed"), "{text}");
    assert!(
        text.contains("- attempts: 3"),
        "attempts is a total: {text}"
    );
}

#[test]
fn a_check_that_outlives_verify_timeout_seconds_counts_as_failed() {
    let tmp = TempDir::new().unwrap();
    let body = claimed_with_verify(slow_check());
    let (home, work, todo_file) = setup_proj(&tmp, &body);
    write_toml(&work, "verify_timeout_seconds = 1\n");

    let started = Instant::now();
    let out = todo(
        &home,
        &work,
        &["--json", "done", "T-001", "--agent", "alice"],
    );
    let elapsed = started.elapsed();

    let json = assert_json_error(&out, "VERIFY_FAILED", 1);
    assert_eq!(json["error"]["timed_out"], true, "{json}");
    assert_eq!(
        json["error"]["last_line"], "timed out after 1 seconds",
        "{json}"
    );
    assert!(
        elapsed.as_secs() < 25,
        "the check was stopped, not waited for: {elapsed:?}"
    );
    assert!(
        read_text(&todo_file)
            .contains("- note (2026-11-15, alice): verify failed — timed out after 1 seconds\n"),
        "the timeout is a failed check in the file"
    );
}

#[test]
fn a_check_that_cannot_start_is_verify_not_run_and_writes_nothing() {
    let tmp = TempDir::new().unwrap();
    let body = claimed_with_verify(&fail_check("never run"));
    let (home, work, todo_file) = setup_proj(&tmp, &body);
    write_toml(
        &work,
        "verify_shell = [\"todo-test-no-such-shell\", \"-c\"]\n",
    );
    let before = fs::read(&todo_file).unwrap();

    let out = todo(
        &home,
        &work,
        &["--json", "done", "T-001", "--agent", "alice"],
    );
    assert_json_error(&out, "VERIFY_NOT_RUN", 5);
    assert_eq!(fs::read(&todo_file).unwrap(), before, "nothing is written");
}

#[test]
fn done_of_a_task_without_verify_behaves_as_before() {
    let tmp = TempDir::new().unwrap();
    let body = file(&[block(
        "T-001",
        "Plain task",
        &[
            "status: claimed",
            "owner: alice",
            "claimed: 2026-11-15T10:00+01:00",
            "priority: P1 · difficulty: 2",
            "note (2026-11-15, alice): added",
        ],
    )]);
    let (home, work, todo_file) = setup_proj(&tmp, &body);

    let out = todo(&home, &work, &["done", "T-001", "--agent", "alice"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    assert_eq!(
        without_stamps(&read_text(&todo_file)),
        file(&[block(
            "T-001",
            "Plain task",
            &[
                "status: done",
                "owner: alice",
                "priority: P1 · difficulty: 2",
                "note (2026-11-15, alice): added",
                "note (2026-11-15, alice): done",
            ],
        )])
    );
}

#[test]
fn a_refused_done_is_refused_before_any_check_runs() {
    let tmp = TempDir::new().unwrap();
    let verify = format!("verify: {}", marker_check("ran.txt"));
    let body = file(&[block(
        "T-001",
        "Already finished",
        &[
            "status: done",
            "owner: alice",
            "priority: P1 · difficulty: 2",
            &verify,
            "note (2026-11-15, alice): added",
        ],
    )]);
    let (home, work, _todo_file) = setup_proj(&tmp, &body);

    // Done cannot be done again (R-WRITE-9), so the check must not run.
    let out = todo(&home, &work, &["done", "T-001", "--agent", "alice"]);
    assert_eq!(out.status.code(), Some(1), "stderr: {}", stderr_text(&out));
    assert!(
        !work.join("ran.txt").exists(),
        "the check ran for a refused change"
    );
}

#[test]
fn a_reopened_task_loses_verified_and_set_cannot_write_attempts_or_verified() {
    let tmp = TempDir::new().unwrap();
    let verify = format!("verify: {}", pass_check());
    let body = file(&[block(
        "T-001",
        "Finished",
        &[
            "status: done",
            "owner: alice",
            "priority: P1 · difficulty: 2",
            &verify,
            "verified: 2026-11-01",
            "attempts: 1",
            "note (2026-11-01, alice): added",
        ],
    )]);
    let (home, work, todo_file) = setup_proj(&tmp, &body);

    for field in ["attempts=5", "verified=2026-11-15"] {
        let out = todo(
            &home,
            &work,
            &["set", "T-001", "--field", field, "--agent", "alice"],
        );
        assert_eq!(out.status.code(), Some(1), "stderr: {}", stderr_text(&out));
        assert!(
            stderr_text(&out).contains("cannot change"),
            "{}",
            stderr_text(&out)
        );
    }
    let out = todo(
        &home,
        &work,
        &["set", "T-001", "--unset", "verified", "--agent", "alice"],
    );
    assert_eq!(out.status.code(), Some(1), "stderr: {}", stderr_text(&out));
    assert_eq!(read_text(&todo_file), body, "a refused set changes nothing");

    let out = todo(
        &home,
        &work,
        &[
            "reopen",
            "T-001",
            "--agent",
            "alice",
            "--note",
            "check again",
        ],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let text = without_stamps(&read_text(&todo_file));
    assert!(!text.contains("verified:"), "{text}");
    assert!(text.contains("- attempts: 1\n"), "attempts stays: {text}");
}
