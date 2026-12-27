//! CLI tests for `files: none`: a task that says it has no files needs no commit (R-SCOPE-4;
//! GitHub issue 8).

mod common;
#[path = "support/git.rs"]
mod git_support;

use tempfile::TempDir;

use common::{FIXTURE_MARKER, run_todo, setup_proj, stderr_text};
use git_support::init;

const NOW: &str = "2026-11-15T14:30:00+01:00";

fn body(files: &str) -> String {
    format!(
        "{FIXTURE_MARKER}<!-- todo-format: 3 -->\n## Queue\n\n### T-001 · A hand step\n- status: claimed\n- owner: alice\n- claimed: 2026-11-15T14:00:00+01:00\n- priority: P1\n- difficulty: 1\n- files: {files}\n"
    )
}

fn done(tmp: &TempDir, files: &str) -> std::process::Output {
    let (home, work, _) = setup_proj(tmp, &body(files));
    init(&work);
    run_todo(
        &home,
        &work,
        &[
            "done",
            "T-001",
            "--agent",
            "alice",
            "--note",
            "checked by hand",
        ],
        &[("TODO_TEST_NOW", NOW)],
    )
    .expect("run todo")
}

#[test]
fn files_none_needs_no_commit() {
    for files in [
        "none (hand step in the installed app)",
        "none",
        "\u{2014}",
        "-",
    ] {
        let tmp = TempDir::new().unwrap();
        let out = done(&tmp, files);
        assert!(out.status.success(), "{files}: {}", stderr_text(&out));
    }
}

#[test]
fn a_real_file_list_still_needs_the_commit() {
    let tmp = TempDir::new().unwrap();
    let out = done(&tmp, "src/a.rs");
    assert_eq!(out.status.code(), Some(1), "{}", stderr_text(&out));
    assert!(
        stderr_text(&out).contains("--commit HEAD"),
        "{}",
        stderr_text(&out)
    );
}
