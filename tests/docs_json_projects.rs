//! The examples in `docs/json.md` for projects, reports, waves and plans have the keys of the real
//! output.

// The helpers panic when the document or an example is wrong, which is how a test fails, as in
// the other test files (AGENTS.md "Test rules").
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;
#[path = "support/docs_json.rs"]
mod docs_json_support;

use common::{parse_json, run_in, stderr_text, todo_bin};
use docs_json_support::{SHOW_FIXTURE, assert_same_keys, json_doc, json_example};
use std::fs;
use std::path::Path;
use tempfile::TempDir;

/// A readable `TODO.md` for the project examples (REL-5, T-093).
const PROJECT_FIXTURE: &str = "\
<!-- TEST FIXTURE: invented data, not a real task list -->
<!-- todo-format: 2 -->
<!-- todo-tool: 0.6.0 -->
# Fixture

## Tasks

### T-001 · First task
- status: open
- owner: —
- priority: P1
";

/// Writes `PROJECT_FIXTURE` as `<dir>/renderer/TODO.md` and returns the folder.
fn project_folder(dir: &Path) -> std::path::PathBuf {
    let folder = dir.join("renderer");
    fs::create_dir_all(&folder).expect("create project folder");
    fs::write(folder.join("TODO.md"), PROJECT_FIXTURE).expect("write TODO.md");
    folder
}

/// `todo` in `folder` with the register at `register`.
fn project_todo(folder: &Path, register: &Path, args: &[&str]) -> std::process::Output {
    todo_bin()
        .current_dir(folder)
        .env("TODO_REGISTER", register)
        .args(args)
        .output()
        .expect("run todo")
}

#[test]
fn project_add_example_in_json_md_has_the_keys_of_project_add_json() {
    let doc = json_doc();
    let example = json_example(&doc, "### `todo project add --json`");

    let dir = TempDir::new().expect("tempdir");
    let folder = project_folder(dir.path());
    let register = dir.path().join("register").join("projects.json");
    let out = project_todo(&folder, &register, &["--json", "project", "add"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let real = parse_json(&out.stdout);

    assert_eq!(example["schema"], real["schema"]);
    assert_same_keys(&example["data"], &real["data"], "project add --json");
}

#[test]
fn project_remove_example_in_json_md_has_the_keys_of_project_remove_json() {
    let doc = json_doc();
    let example = json_example(&doc, "### `todo project remove <name|path> --json`");

    let dir = TempDir::new().expect("tempdir");
    let folder = project_folder(dir.path());
    let register = dir.path().join("register").join("projects.json");
    let added = project_todo(&folder, &register, &["project", "add"]);
    assert!(added.status.success(), "stderr: {}", stderr_text(&added));
    let out = project_todo(
        &folder,
        &register,
        &["--json", "project", "remove", "renderer"],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let real = parse_json(&out.stdout);

    assert_eq!(example["schema"], real["schema"]);
    assert_same_keys(&example["data"], &real["data"], "project remove --json");
}

#[test]
fn project_list_example_in_json_md_has_the_keys_of_project_list_json() {
    let doc = json_doc();
    let example = json_example(&doc, "### `todo project list --json`");

    let dir = TempDir::new().expect("tempdir");
    let folder = project_folder(dir.path());
    let register = dir.path().join("register").join("projects.json");
    let added = project_todo(&folder, &register, &["project", "add"]);
    assert!(added.status.success(), "stderr: {}", stderr_text(&added));
    let out = project_todo(&folder, &register, &["--json", "project", "list"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let real = parse_json(&out.stdout);

    assert_eq!(example["schema"], real["schema"]);
    assert_same_keys(&example["data"], &real["data"], "project list --json");
    assert_same_keys(
        &example["data"]["projects"][0],
        &real["data"]["projects"][0],
        "project list --json project",
    );
}

#[test]
fn overview_example_in_json_md_has_the_keys_of_overview_json() {
    let doc = json_doc();
    let example = json_example(&doc, "### `todo overview --json`");

    let dir = TempDir::new().expect("tempdir");
    let folder = project_folder(dir.path());
    let register = dir.path().join("register").join("projects.json");
    let added = project_todo(&folder, &register, &["project", "add"]);
    assert!(added.status.success(), "stderr: {}", stderr_text(&added));
    // A second project whose file is gone, which shows the problem keys.
    let archive = dir.path().join("archiv");
    fs::create_dir_all(&archive).expect("create archive folder");
    fs::write(archive.join("TODO.md"), PROJECT_FIXTURE).expect("write TODO.md");
    let added = project_todo(&archive, &register, &["project", "add", "--name", "archiv"]);
    assert!(added.status.success(), "stderr: {}", stderr_text(&added));
    fs::remove_file(archive.join("TODO.md")).expect("remove TODO.md");

    let out = project_todo(&folder, &register, &["--json", "overview"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let real = parse_json(&out.stdout);

    assert_eq!(example["schema"], real["schema"]);
    assert_same_keys(&example["data"], &real["data"], "overview --json");
    assert_same_keys(
        &example["data"]["projects"][0],
        &real["data"]["projects"][0],
        "overview --json project",
    );
    assert_same_keys(
        &example["data"]["projects"][1],
        &real["data"]["projects"][1],
        "overview --json problem project",
    );
}

#[test]
fn report_example_in_json_md_has_the_keys_of_report_json() {
    let doc = json_doc();
    let example = json_example(&doc, "### `todo report --html --json`");

    let dir = TempDir::new().expect("tempdir");
    fs::write(dir.path().join("TODO.md"), SHOW_FIXTURE).expect("write TODO.md");
    let out = run_in(dir.path(), &["--json", "report", "--html"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let real = parse_json(&out.stdout);

    assert_eq!(example["schema"], real["schema"]);
    assert_same_keys(&example["data"], &real["data"], "report --html --json");
}

/// Fixture for the `waves` example: one task per wave, and one blocked task apart (T-163).
const WAVES_FIXTURE: &str = "\
<!-- TEST FIXTURE: invented data, not a real task list -->
<!-- todo-format: 3 -->
# Waves example

## Work

### T-001 · Parse the config
- status: open
- owner: —
- priority: P1
- difficulty: 1
- files: src/config.rs
- why: the loader needs the values
- accept: the tests pass
- steps:
  1. open the parser
- verify: cargo test config

### T-002 · Load the config
- status: open
- owner: —
- priority: P1
- difficulty: 2
- files: src/config.rs
- depends: T-001

### T-003 · Blocked for now
- status: blocked
- owner: —
- priority: P2
- difficulty: 3
- note (2026-11-20, bob): blocked — waiting for the key
";

#[test]
fn waves_example_in_json_md_has_the_keys_of_waves_json() {
    let doc = json_doc();
    let example = json_example(&doc, "### `todo waves --json`");

    let dir = TempDir::new().expect("tempdir");
    fs::write(dir.path().join("TODO.md"), WAVES_FIXTURE).expect("write TODO.md");
    // The levels of the example, set in todo.toml so the example does not depend on the defaults.
    fs::write(
        dir.path().join("todo.toml"),
        "difficulties = [\"1\", \"2\", \"3\", \"4\", \"5\"]\n",
    )
    .expect("write todo.toml");
    let out = run_in(dir.path(), &["waves", "--json"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let real = parse_json(&out.stdout);

    assert_eq!(example["schema"], real["schema"]);
    assert_same_keys(&example["data"], &real["data"], "waves --json");
}

/// Fixture for the `plan` example: one task in each group, and a done task that is verified.
const PLAN_FIXTURE: &str = "\
<!-- TEST FIXTURE: invented data, not a real task list -->
<!-- todo-format: 3 -->
# Fixture

## Work

### T-003 · Retry the upload
- status: blocked
- priority: P2
- difficulty: 2
- attempts: 2
- note (2026-11-15, alice): stuck — the build breaks

### T-001 · Renderer lighting
- status: open
- priority: P1
- difficulty: 4

### T-002 · Load the config
- status: open
- priority: P1
- difficulty: 1
- why: small

### T-004 · Write the notes
- status: open
- priority: P2

### T-005 · Shader design
- status: open
- priority: P1
- difficulty: 3
- final: the design is open

### T-006 · Parse the config
- status: done
- owner: alice
- priority: P2
- difficulty: 1
- verify: cargo test
";

#[test]
fn plan_example_in_json_md_has_the_keys_of_plan_json() {
    let doc = json_doc();
    let example = json_example(&doc, "### `todo plan --json`");

    let dir = TempDir::new().expect("tempdir");
    fs::write(dir.path().join("TODO.md"), PLAN_FIXTURE).expect("write TODO.md");
    let out = run_in(dir.path(), &["--json", "plan"]);
    // A list with work in its first four groups exits 1 (R-LEVEL-2).
    assert_eq!(out.status.code(), Some(1), "stderr: {}", stderr_text(&out));
    let real = parse_json(&out.stdout);

    assert_eq!(example["schema"], real["schema"]);
    assert_same_keys(&example["data"], &real["data"], "plan --json");
}
