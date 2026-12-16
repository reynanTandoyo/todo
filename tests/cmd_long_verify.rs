//! CLI tests for `verify_refuse`: `done` stops before it runs a verify line that builds or installs
//! (R-VERIFY-8; GitHub issue 7). The lines below only echo, so nothing really builds.

mod common;

use std::path::{Path, PathBuf};
use std::process::Output;

use tempfile::TempDir;

use common::{
    FIXTURE_MARKER, parse_json, read_text, run_todo, setup_proj, stderr_text, write_toml,
};

const NOW: &str = "2026-11-15T12:00:00+01:00";

/// A claimed task whose check is `echo pnpm build:custom`: it matches a default pattern and cannot
/// harm anything if it runs.
fn project(tmp: &TempDir, toml: Option<&str>) -> (PathBuf, PathBuf, PathBuf) {
    let text = format!(
        "{FIXTURE_MARKER}<!-- todo-format: 3 -->\n## Queue\n\n### T-001 · A task\n- status: claimed\n- owner: alice\n- claimed: 2026-11-15T11:30:00+01:00\n- priority: P1\n- verify: echo pnpm build:custom\n"
    );
    let (home, work, todo_file) = setup_proj(tmp, &text);
    if let Some(toml) = toml {
        write_toml(&work, toml);
    }
    (home, work, todo_file)
}

fn done(home: &Path, work: &Path, extra: &[&str]) -> Output {
    let mut args = vec!["done", "T-001", "--agent", "alice"];
    args.extend_from_slice(extra);
    run_todo(home, work, &args, &[("TODO_TEST_NOW", NOW)]).unwrap()
}

#[test]
fn done_stops_before_running_a_line_that_matches_a_build_pattern() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = project(&tmp, None);
    let before = read_text(&todo_file);
    let out = done(&home, &work, &["--json"]);
    assert_eq!(out.status.code(), Some(1), "{}", stderr_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "VERIFY_TOO_LONG", "{json}");
    assert_eq!(json["error"]["pattern"], "pnpm build", "{json}");
    assert!(
        json["error"]["message"]
            .as_str()
            .unwrap()
            .contains("--defer-verify"),
        "{json}"
    );
    // Nothing ran and nothing was written: no verify log, no attempt, the task is still claimed.
    assert_eq!(read_text(&todo_file), before);
}

#[test]
fn allow_long_verify_runs_it_and_defer_verify_finishes_without_it() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = project(&tmp, None);
    let out = done(&home, &work, &["--allow-long-verify"]);
    assert!(out.status.success(), "{}", stderr_text(&out));
    assert!(read_text(&todo_file).contains("- verified: "));

    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = project(&tmp, None);
    let out = done(&home, &work, &["--defer-verify"]);
    assert!(out.status.success(), "{}", stderr_text(&out));
    assert!(read_text(&todo_file).contains("verify deferred"));
}

#[test]
fn an_empty_list_switches_the_refusal_off_and_a_custom_pattern_matches() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = project(&tmp, Some("verify_refuse = []\n"));
    let out = done(&home, &work, &[]);
    assert!(out.status.success(), "{}", stderr_text(&out));

    let tmp = TempDir::new().unwrap();
    let (home, work, _) = project(&tmp, Some("verify_refuse = [\"OTHERTHING\"]\n"));
    let out = done(&home, &work, &[]);
    assert!(
        out.status.success(),
        "the default pattern no longer applies: {}",
        stderr_text(&out)
    );

    let tmp = TempDir::new().unwrap();
    let (home, work, _) = project(&tmp, Some("verify_refuse = [\"BUILD:CUSTOM\"]\n"));
    let out = done(&home, &work, &[]);
    assert_eq!(out.status.code(), Some(1), "{}", stderr_text(&out));
    assert!(
        stderr_text(&out).contains("BUILD:CUSTOM") || stderr_text(&out).contains("build:custom")
    );
}

#[test]
fn check_warns_about_a_line_that_done_would_refuse() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = project(&tmp, None);
    let out = run_todo(
        &home,
        &work,
        &["check", "--agent", "alice"],
        &[("TODO_TEST_NOW", NOW)],
    )
    .unwrap();
    assert!(out.status.success(), "{}", stderr_text(&out));
    assert!(
        stderr_text(&out).contains("long-build pattern"),
        "{}",
        stderr_text(&out)
    );
}
