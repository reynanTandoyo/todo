//! CLI tests for the warnings about a `files` entry that names a folder without the trailing `/` (GitHub
//! issue 14) or is a remark, not a path (GitHub issue 15), from `add`, `set` and `check` (R-SCOPE-1). A
//! warning never changes an exit code.

mod common;

use tempfile::TempDir;

use common::{FIXTURE_MARKER, parse_json, read_text, run_todo, setup_proj, stderr_text};

const NOW: &str = "2026-11-15T12:00:00+01:00";

/// One task, `T-001`, with no `files` line.
fn body() -> String {
    format!(
        "{FIXTURE_MARKER}<!-- todo-format: 3 -->\n## Queue\n\n### T-001 · A task\n- status: open\n- priority: P1\n"
    )
}

#[test]
fn set_files_warns_about_a_folder_without_a_slash() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &body());
    std::fs::create_dir_all(work.join("src/host")).expect("create src/host");
    let out = run_todo(
        &home,
        &work,
        &[
            "set",
            "T-001",
            "--agent",
            "alice",
            "--yes",
            "--files",
            "src/host, src/a.rs",
        ],
        &[("TODO_TEST_NOW", NOW)],
    )
    .expect("run todo");
    assert!(out.status.success(), "{}", stderr_text(&out));
    let stderr = stderr_text(&out);
    assert!(
        stderr.contains("T-001: files: \"src/host\" is a folder; write it as \"src/host/\""),
        "{stderr}"
    );
    assert!(!stderr.contains("\"src/a.rs\""), "{stderr}");
    assert!(read_text(&todo_file).contains("- files: src/host, src/a.rs"));
}

#[test]
fn set_files_is_quiet_for_a_folder_with_a_slash_and_for_a_missing_path() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, &body());
    std::fs::create_dir_all(work.join("src/host")).expect("create src/host");
    let out = run_todo(
        &home,
        &work,
        &[
            "set",
            "T-001",
            "--agent",
            "alice",
            "--yes",
            "--files",
            "src/host/, src/new, src/*.rs",
        ],
        &[("TODO_TEST_NOW", NOW)],
    )
    .expect("run todo");
    assert!(out.status.success(), "{}", stderr_text(&out));
    assert!(
        !stderr_text(&out).contains("is a folder"),
        "{}",
        stderr_text(&out)
    );
}

#[test]
fn set_without_files_does_not_warn() {
    let tmp = TempDir::new().unwrap();
    let text = format!("{}- files: src/host\n", body());
    let (home, work, _) = setup_proj(&tmp, &text);
    std::fs::create_dir_all(work.join("src/host")).expect("create src/host");
    let out = run_todo(
        &home,
        &work,
        &[
            "set",
            "T-001",
            "--agent",
            "alice",
            "--yes",
            "--priority",
            "P2",
        ],
        &[("TODO_TEST_NOW", NOW)],
    )
    .expect("run todo");
    assert!(out.status.success(), "{}", stderr_text(&out));
    assert!(
        !stderr_text(&out).contains("is a folder"),
        "{}",
        stderr_text(&out)
    );
}

#[test]
fn add_files_warns_about_a_folder_without_a_slash() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, &body());
    std::fs::create_dir_all(work.join("src/host")).expect("create src/host");
    let out = run_todo(
        &home,
        &work,
        &[
            "add",
            "--title",
            "Second task",
            "--priority",
            "P1",
            "--difficulty",
            "1",
            "--agent",
            "alice",
            "--files",
            "src/host",
        ],
        &[("TODO_TEST_NOW", NOW)],
    )
    .expect("run todo");
    assert!(out.status.success(), "{}", stderr_text(&out));
    assert!(
        stderr_text(&out)
            .contains("T-002: files: \"src/host\" is a folder; write it as \"src/host/\""),
        "{}",
        stderr_text(&out)
    );
}

#[test]
fn add_json_carries_the_warning() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, &body());
    std::fs::create_dir_all(work.join("src/host")).expect("create src/host");
    let out = run_todo(
        &home,
        &work,
        &[
            "--json",
            "add",
            "--title",
            "Second task",
            "--priority",
            "P1",
            "--difficulty",
            "1",
            "--agent",
            "alice",
            "--files",
            "src/host",
        ],
        &[("TODO_TEST_NOW", NOW)],
    )
    .expect("run todo");
    assert!(out.status.success(), "{}", stderr_text(&out));
    let envelope = parse_json(&out.stdout);
    let warnings = envelope["warnings"]
        .as_array()
        .unwrap_or_else(|| panic!("no warnings array in {envelope}"));
    let joined = warnings
        .iter()
        .filter_map(serde_json::Value::as_str)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(joined.contains("is a folder"), "{envelope}");
}

#[test]
fn set_files_warns_about_a_remark_entry() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &body());
    let out = run_todo(
        &home,
        &work,
        &[
            "set",
            "T-001",
            "--agent",
            "alice",
            "--yes",
            "--files",
            "bindings.ts (generated), src/a.rs",
        ],
        &[("TODO_TEST_NOW", NOW)],
    )
    .expect("run todo");
    assert!(out.status.success(), "{}", stderr_text(&out));
    let stderr = stderr_text(&out);
    assert!(
        stderr.contains(
            "T-001: files: \"bindings.ts (generated)\" is not a path; write it as \"bindings.ts\""
        ),
        "{stderr}"
    );
    assert!(!stderr.contains("\"src/a.rs\""), "{stderr}");
    assert!(read_text(&todo_file).contains("- files: bindings.ts (generated), src/a.rs"));
}

#[test]
fn a_path_that_exists_with_brackets_is_not_a_remark() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, &body());
    std::fs::write(work.join("notes (old)"), "kept\n").expect("create notes (old)");
    let out = run_todo(
        &home,
        &work,
        &[
            "set",
            "T-001",
            "--agent",
            "alice",
            "--yes",
            "--files",
            "notes (old)",
        ],
        &[("TODO_TEST_NOW", NOW)],
    )
    .expect("run todo");
    assert!(out.status.success(), "{}", stderr_text(&out));
    assert!(
        !stderr_text(&out).contains("is not a path"),
        "{}",
        stderr_text(&out)
    );
}

#[test]
fn add_files_warns_about_a_remark_entry() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, &body());
    let out = run_todo(
        &home,
        &work,
        &[
            "add",
            "--title",
            "Second task",
            "--priority",
            "P1",
            "--difficulty",
            "1",
            "--agent",
            "alice",
            "--files",
            "bindings.ts (generated)",
        ],
        &[("TODO_TEST_NOW", NOW)],
    )
    .expect("run todo");
    assert!(out.status.success(), "{}", stderr_text(&out));
    assert!(
        stderr_text(&out).contains(
            "T-002: files: \"bindings.ts (generated)\" is not a path; write it as \"bindings.ts\""
        ),
        "{}",
        stderr_text(&out)
    );
}

#[test]
fn check_warns_about_a_remark_entry_in_files() {
    let tmp = TempDir::new().unwrap();
    let text = format!("{}- files: bindings.ts (generated)\n", body());
    let (home, work, _) = setup_proj(&tmp, &text);
    let out = run_todo(&home, &work, &["check"], &[]).expect("run todo");
    // A warning does not change the exit code.
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    assert!(
        stderr_text(&out).contains(
            "T-001: files: \"bindings.ts (generated)\" is not a path; write it as \"bindings.ts\""
        ),
        "{}",
        stderr_text(&out)
    );
}

#[test]
fn add_files_with_field_files_is_a_usage_error() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, &body());
    let before = read_text(&todo_file);
    let out = run_todo(
        &home,
        &work,
        &[
            "set",
            "T-001",
            "--agent",
            "alice",
            "--yes",
            "--add-files",
            "src/a.rs",
            "--note",
            "x",
            "--field",
            "files=src/b.rs",
        ],
        &[("TODO_TEST_NOW", NOW)],
    )
    .expect("run todo");
    assert_eq!(out.status.code(), Some(2), "{}", stderr_text(&out));
    assert!(
        stderr_text(&out).contains("--add-files cannot be combined with --field files=..."),
        "{}",
        stderr_text(&out)
    );
    assert_eq!(read_text(&todo_file), before);
}
