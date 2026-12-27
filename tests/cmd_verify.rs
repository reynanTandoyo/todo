//! CLI tests for the `verify` command, for one task and for a wave (T-158; R-VERIFY-1, R-VERIFY-2,
//! R-CHECK-1, NFR-5, NFR-6). The checks that `done` and `apply` run are in the `cmd_verify_*` files.
//!
//! The checks are tiny invented commands that pass, fail or outlive a short timeout. Each runs on the
//! default shell of the platform, so the same test passes on Windows and Linux.

mod common;
#[path = "support/verify.rs"]
mod verify_support;

use common::{parse_json, read_text, setup_proj, stderr_text, stdout_text, write_toml};
use std::time::Instant;
use tempfile::TempDir;
use verify_support::{
    assert_json_error, block, claimed_with_verify, fail_check, file, marker_check, pass_check,
    slow_check, todo, without_stamps,
};

// ---------------------------------------------------------------------------------------------
// `todo verify <task>`
// ---------------------------------------------------------------------------------------------

#[test]
fn verify_task_runs_the_check_and_changes_nothing() {
    let tmp = TempDir::new().unwrap();
    let body = claimed_with_verify(&marker_check("ran.txt"));
    let (home, work, todo_file) = setup_proj(&tmp, &body);

    let out = todo(&home, &work, &["verify", "T-001", "--agent", "planner"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    assert!(
        stdout_text(&out).contains("T-001: verify passed"),
        "{}",
        stdout_text(&out)
    );
    assert!(work.join("ran.txt").exists());
    assert_eq!(read_text(&todo_file), body, "TODO.md is not changed");

    let out = todo(
        &home,
        &work,
        &["--json", "verify", "T-001", "--agent", "planner"],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["schema"], "todo.verify.v1");
    assert_eq!(json["data"]["task"], "T-001");
    assert_eq!(json["data"]["passed"], true);
    assert_eq!(read_text(&todo_file), body);
}

#[test]
fn verify_task_that_fails_exits_1_shows_the_last_lines_and_changes_nothing() {
    let tmp = TempDir::new().unwrap();
    let body = claimed_with_verify(&fail_check("tests failed"));
    let (home, work, todo_file) = setup_proj(&tmp, &body);

    let out = todo(&home, &work, &["verify", "T-001", "--agent", "planner"]);
    assert_eq!(out.status.code(), Some(1), "stderr: {}", stderr_text(&out));
    assert!(
        stderr_text(&out).contains("verify of T-001 failed"),
        "{}",
        stderr_text(&out)
    );
    assert!(
        stderr_text(&out).contains("tests failed"),
        "{}",
        stderr_text(&out)
    );
    assert_eq!(read_text(&todo_file), body);

    let out = todo(
        &home,
        &work,
        &["--json", "verify", "T-001", "--agent", "planner"],
    );
    assert_json_error(&out, "VERIFY_FAILED", 1);
}

#[test]
fn verify_task_without_a_verify_line_has_nothing_to_run() {
    let tmp = TempDir::new().unwrap();
    let body = file(&[block(
        "T-001",
        "No check",
        &["status: open", "priority: P1 · difficulty: 2"],
    )]);
    let (home, work, _todo_file) = setup_proj(&tmp, &body);

    let out = todo(
        &home,
        &work,
        &["--json", "verify", "T-001", "--agent", "planner"],
    );
    assert_json_error(&out, "MISSING_FIELD", 1);
}

#[test]
fn verify_task_with_verify_false_is_verify_not_run() {
    let tmp = TempDir::new().unwrap();
    let body = claimed_with_verify(&fail_check("never"));
    let (home, work, _todo_file) = setup_proj(&tmp, &body);
    write_toml(&work, "verify = false\n");

    let out = todo(
        &home,
        &work,
        &["--json", "verify", "T-001", "--agent", "planner"],
    );
    assert_json_error(&out, "VERIFY_NOT_RUN", 5);
}

// ---------------------------------------------------------------------------------------------
// `todo verify --wave`
// ---------------------------------------------------------------------------------------------

/// A wave in mode `wave`: T-001 done and not yet checked (passes), T-002 done and not yet checked
/// (fails), T-003 already verified, T-004 open, T-005 done without a check.
fn wave_body() -> String {
    let pass = format!("verify: {}", pass_check());
    let fail = format!("verify: {}", fail_check("two failed"));
    file(&[
        block(
            "T-001",
            "Passes",
            &[
                "status: done",
                "owner: alice",
                "priority: P1 · difficulty: 2",
                &pass,
                "note (2026-11-15, alice): added",
            ],
        ),
        block(
            "T-002",
            "Fails",
            &[
                "status: done",
                "owner: alice",
                "priority: P1 · difficulty: 2",
                &fail,
                "note (2026-11-15, alice): added",
            ],
        ),
        block(
            "T-003",
            "Checked before",
            &[
                "status: done",
                "owner: alice",
                "priority: P1 · difficulty: 2",
                &pass,
                "verified: 2026-11-01",
                "note (2026-11-01, alice): added",
            ],
        ),
        block(
            "T-004",
            "Still open",
            &["status: open", "priority: P1 · difficulty: 2", &fail],
        ),
        block(
            "T-005",
            "No check",
            &[
                "status: done",
                "owner: alice",
                "priority: P1 · difficulty: 2",
                "note (2026-11-15, alice): added",
            ],
        ),
    ])
}

#[test]
fn wave_checks_each_done_task_once_and_records_the_results_in_file_order() {
    let tmp = TempDir::new().unwrap();
    let body = wave_body();
    let (home, work, todo_file) = setup_proj(&tmp, &body);
    write_toml(&work, "verify_when = \"wave\"\n");

    let out = todo(&home, &work, &["verify", "--wave", "--agent", "planner"]);
    assert_eq!(out.status.code(), Some(1), "stderr: {}", stderr_text(&out));
    let shown = stdout_text(&out);
    assert!(shown.contains("passed: T-001"), "{shown}");
    assert!(shown.contains("failed: T-002: two failed"), "{shown}");
    assert!(
        shown.contains("given back (blocked, as stuck): T-002"),
        "{shown}"
    );

    let verify = format!("verify: {}", pass_check());
    let fail = format!("verify: {}", fail_check("two failed"));
    assert_eq!(
        without_stamps(&read_text(&todo_file)),
        file(&[
            block(
                "T-001",
                "Passes",
                &[
                    "status: done",
                    "owner: alice",
                    "priority: P1 · difficulty: 2",
                    &verify,
                    "verified: 2026-11-15",
                    "note (2026-11-15, alice): added",
                ],
            ),
            block(
                "T-002",
                "Fails",
                &[
                    "status: blocked",
                    "owner: —",
                    "priority: P1 · difficulty: 2",
                    &fail,
                    "attempts: 1",
                    "note (2026-11-15, alice): added",
                    "note (2026-11-15, planner): stuck — verify failed after done: two failed",
                ],
            ),
            block(
                "T-003",
                "Checked before",
                &[
                    "status: done",
                    "owner: alice",
                    "priority: P1 · difficulty: 2",
                    &verify,
                    "verified: 2026-11-01",
                    "note (2026-11-01, alice): added",
                ],
            ),
            block(
                "T-004",
                "Still open",
                &["status: open", "priority: P1 · difficulty: 2", &fail]
            ),
            block(
                "T-005",
                "No check",
                &[
                    "status: done",
                    "owner: alice",
                    "priority: P1 · difficulty: 2",
                    "note (2026-11-15, alice): added"
                ],
            ),
        ])
    );
}

#[test]
fn wave_json_lists_passed_failed_and_given_back() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _todo_file) = setup_proj(&tmp, &wave_body());
    write_toml(&work, "verify_when = \"wave\"\n");

    let out = todo(
        &home,
        &work,
        &["--json", "verify", "--wave", "--agent", "planner"],
    );
    assert_eq!(out.status.code(), Some(1), "stderr: {}", stderr_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["schema"], "todo.verify.v1");
    assert_eq!(json["ok"], true);
    assert_eq!(json["data"]["checked"], 2);
    assert_eq!(json["data"]["passed"], serde_json::json!(["T-001"]));
    assert_eq!(json["data"]["failed"][0]["task"], "T-002");
    assert_eq!(json["data"]["failed"][0]["last_line"], "two failed");
    assert_eq!(json["data"]["failed"][0]["exit_code"], 1);
    assert_eq!(json["data"]["failed"][0]["timed_out"], false);
    assert_eq!(json["data"]["given_back"], serde_json::json!(["T-002"]));
}

#[test]
fn wave_exits_0_when_every_check_passes() {
    let tmp = TempDir::new().unwrap();
    let verify = format!("verify: {}", pass_check());
    let body = file(&[block(
        "T-001",
        "Passes",
        &[
            "status: done",
            "owner: alice",
            "priority: P1 · difficulty: 2",
            &verify,
        ],
    )]);
    let (home, work, todo_file) = setup_proj(&tmp, &body);
    write_toml(&work, "verify_when = \"wave\"\n");

    let out = todo(&home, &work, &["verify", "--wave", "--agent", "planner"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    assert!(read_text(&todo_file).contains("- verified: 2026-11-15\n"));
}

#[test]
fn wave_refuses_while_a_task_is_claimed_unless_forced() {
    let tmp = TempDir::new().unwrap();
    let verify = format!("verify: {}", pass_check());
    let body = file(&[
        block(
            "T-001",
            "Passes",
            &[
                "status: done",
                "owner: alice",
                "priority: P1 · difficulty: 2",
                &verify,
            ],
        ),
        block(
            "T-009",
            "Being edited",
            &[
                "status: claimed",
                "owner: bob",
                "claimed: 2026-11-15T10:00+01:00",
                "priority: P1 · difficulty: 2",
            ],
        ),
    ]);
    let (home, work, todo_file) = setup_proj(&tmp, &body);
    write_toml(&work, "verify_when = \"wave\"\n");

    let out = todo(
        &home,
        &work,
        &["--json", "verify", "--wave", "--agent", "planner"],
    );
    let json = assert_json_error(&out, "ALREADY_CLAIMED", 1);
    assert_eq!(json["error"]["candidates"], serde_json::json!(["T-009"]));
    assert_eq!(read_text(&todo_file), body, "nothing is checked or written");

    let out = todo(
        &home,
        &work,
        &["verify", "--wave", "--agent", "planner", "--force"],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    assert!(read_text(&todo_file).contains("- verified: 2026-11-15\n"));
}

#[test]
fn wave_with_verify_false_is_verify_not_run() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &wave_body());
    write_toml(&work, "verify = false\n");
    let before = read_text(&todo_file);

    let out = todo(
        &home,
        &work,
        &["--json", "verify", "--wave", "--agent", "planner"],
    );
    assert_json_error(&out, "VERIFY_NOT_RUN", 5);
    assert_eq!(read_text(&todo_file), before);
}

#[test]
fn wave_with_nothing_to_check_says_so_and_exits_0() {
    let tmp = TempDir::new().unwrap();
    let body = file(&[block(
        "T-001",
        "Open",
        &["status: open", "priority: P1 · difficulty: 2"],
    )]);
    let (home, work, todo_file) = setup_proj(&tmp, &body);

    let out = todo(&home, &work, &["verify", "--wave", "--agent", "planner"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    assert!(
        stdout_text(&out).contains("nothing to check"),
        "{}",
        stdout_text(&out)
    );
    assert_eq!(read_text(&todo_file), body);
}

#[test]
fn verify_needs_a_task_or_wave_and_not_both() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _todo_file) = setup_proj(&tmp, &wave_body());

    let out = todo(&home, &work, &["verify", "--agent", "planner"]);
    assert_eq!(out.status.code(), Some(2), "stderr: {}", stderr_text(&out));
    let out = todo(
        &home,
        &work,
        &["verify", "T-001", "--wave", "--agent", "planner"],
    );
    assert_eq!(out.status.code(), Some(2), "stderr: {}", stderr_text(&out));
}

// ---------------------------------------------------------------------------------------------
// `check` warns about done tasks whose check has not passed (warnings only)
// ---------------------------------------------------------------------------------------------

#[test]
fn check_warns_about_done_tasks_without_a_passed_check_and_keeps_exit_0() {
    let tmp = TempDir::new().unwrap();
    let verify = format!("verify: {}", pass_check());
    let body = file(&[block(
        "T-001",
        "Finished, not checked",
        &[
            "status: done",
            "owner: alice",
            "priority: P1 · difficulty: 2",
            &verify,
        ],
    )]);
    let (home, work, _todo_file) = setup_proj(&tmp, &body);

    let out = todo(&home, &work, &["--json", "check"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let json = parse_json(&out.stdout);
    let warnings = json["warnings"].as_array().unwrap();
    assert!(
        warnings
            .iter()
            .any(|w| w.as_str().unwrap().contains("T-001")
                && w.as_str()
                    .unwrap()
                    .contains("verify command has not passed")),
        "{json}"
    );

    // With verify = false no check can pass, so nothing is warned about.
    write_toml(&work, "verify = false\n");
    let out = todo(&home, &work, &["--json", "check"]);
    let json = parse_json(&out.stdout);
    assert_eq!(json["warnings"], serde_json::json!([]), "{json}");
}

#[test]
fn wave_check_that_outlives_the_timeout_is_given_back_with_the_timeout_as_its_problem() {
    let tmp = TempDir::new().unwrap();
    let verify = format!("verify: {}", slow_check());
    let body = file(&[block(
        "T-001",
        "Too slow",
        &[
            "status: done",
            "owner: alice",
            "priority: P1 · difficulty: 2",
            &verify,
        ],
    )]);
    let (home, work, todo_file) = setup_proj(&tmp, &body);
    write_toml(
        &work,
        "verify_when = \"wave\"\nverify_timeout_seconds = 1\n",
    );

    let started = Instant::now();
    let out = todo(
        &home,
        &work,
        &["--json", "verify", "--wave", "--agent", "planner"],
    );
    assert!(started.elapsed().as_secs() < 25, "the check was stopped");
    assert_eq!(out.status.code(), Some(1), "stderr: {}", stderr_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["data"]["failed"][0]["task"], "T-001", "{json}");
    assert_eq!(json["data"]["failed"][0]["timed_out"], true, "{json}");
    assert_eq!(
        json["data"]["given_back"],
        serde_json::json!(["T-001"]),
        "{json}"
    );

    let text = without_stamps(&read_text(&todo_file));
    assert!(text.contains("- status: blocked\n"), "{text}");
    assert!(
        text.contains("- note (2026-11-15, planner): stuck — verify failed after done: timed out after 1 seconds\n"),
        "{text}"
    );
}
