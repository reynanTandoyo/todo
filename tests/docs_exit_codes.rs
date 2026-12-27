//! Checks the table of error codes in `docs/json.md` (`R-OUT-2`, `R-OUT-3`) against the exit codes
//! that the program really gives. The table and `todo schema` must give the same exit code for every
//! code, and commands that make each code must exit with the code the table gives (REL-5, T-141).

// The helpers panic when the document or a command is wrong, which is how a test fails, as in the
// other test files (AGENTS.md "Test rules").
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;
#[path = "support/exit_code_cases.rs"]
mod exit_code_cases_support;
#[path = "support/exit_code_lists.rs"]
mod exit_code_lists_support;
#[path = "support/git.rs"]
mod git_support;

use common::{parse_json, stderr_text, todo_bin};
use exit_code_cases_support::{ERROR_CASES, Setup};
use git_support::{commit, first_commit};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::Command;
use tempfile::TempDir;

/// `docs/json.md`, read from this repository.
fn json_doc() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("docs")
        .join("json.md");
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// The exit code of each error code in the table of `docs/json.md`. Every exit cell must be a single
/// number, so a row such as `2 (1 for check)` is refused.
fn error_table_exits(doc: &str) -> BTreeMap<String, i64> {
    let mut table = BTreeMap::new();
    let mut in_section = false;
    for line in doc.lines() {
        if line.starts_with("## ") {
            in_section = line.starts_with("## Error Codes");
            continue;
        }
        if !in_section || !line.starts_with("| `") {
            continue;
        }
        let cells: Vec<&str> = line.split('|').map(str::trim).collect();
        let code = cells[1].trim_matches('`').to_owned();
        let exit = cells[2].parse::<i64>().unwrap_or_else(|_| {
            panic!(
                "the exit of {code} in docs/json.md is not a single number: {:?}",
                cells[2]
            )
        });
        assert!(
            table.insert(code.clone(), exit).is_none(),
            "{code} is listed twice in docs/json.md"
        );
    }
    assert!(!table.is_empty(), "no error-code table in docs/json.md");
    table
}

/// The exit code of each error code as `todo schema --json` reports it.
fn schema_error_exits() -> BTreeMap<String, i64> {
    let out = todo_bin()
        .args(["--json", "schema"])
        .output()
        .expect("run todo schema");
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let real = parse_json(&out.stdout);
    real["data"]["error_codes"]
        .as_array()
        .expect("error_codes")
        .iter()
        .map(|entry| {
            (
                entry["code"].as_str().expect("code").to_owned(),
                entry["exit_code"].as_i64().expect("exit_code"),
            )
        })
        .collect()
}

/// `todo --json --file <todo>` plus `args`, run in `work`, with the register at `register`.
fn case_command(todo: &Path, work: &Path, register: &Path, args: &[&str]) -> Command {
    let mut cmd = todo_bin();
    cmd.current_dir(work)
        .env("TODO_REGISTER", register)
        .arg("--json")
        .arg("--file")
        .arg(todo)
        .args(args);
    cmd
}

/// Takes the write lock of `work/TODO.md` in this process, as another todo would hold it. Outside git
/// the state folder is `.todo` next to the file (R-HIST-1).
fn hold_write_lock(work: &Path) -> File {
    let state = work.join(".todo");
    fs::create_dir_all(&state).expect("create state folder");
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(state.join("write.lock"))
        .expect("open write.lock");
    file.try_lock().expect("take the write lock");
    file
}

/// Makes `work` a git repository whose only commit, `T-001: start`, holds TODO.md and `src/a.rs`.
fn start_repo(work: &Path) {
    fs::create_dir_all(work.join("src")).expect("create src");
    fs::write(work.join("src/a.rs"), "pub fn a() {}\n").expect("write src/a.rs");
    first_commit(work, &["TODO.md", "src/a.rs"], "T-001: start");
}

/// Makes `work` a git repository whose first commit holds TODO.md and `src/a.rs`, and whose second
/// commit changes `other.txt`, which lies outside the files of T-001 (`src/`).
fn commit_outside_files(work: &Path) {
    start_repo(work);
    fs::write(work.join("other.txt"), "outside the task\n").expect("write other.txt");
    commit(work, &["other.txt"], "T-001: outside");
}

/// Makes `work` a git repository whose commit holds `src/a.rs`, then changes `src/a.rs` without a
/// commit, so the files of T-001 are not as they are on disk.
fn uncommitted_change(work: &Path) {
    start_repo(work);
    fs::write(work.join("src/a.rs"), "pub fn a() { /* changed */ }\n").expect("write src/a.rs");
}

fn set_read_only(path: &Path, read_only: bool) {
    let mut permissions = fs::metadata(path).expect("metadata").permissions();
    permissions.set_readonly(read_only);
    fs::set_permissions(path, permissions).expect("set permissions");
}

#[test]
fn error_table_in_json_md_matches_todo_schema() {
    assert_eq!(
        error_table_exits(&json_doc()),
        schema_error_exits(),
        "docs/json.md and `todo schema` disagree on an exit code"
    );
}

#[test]
fn error_codes_exit_with_the_code_the_table_gives() {
    let table = error_table_exits(&json_doc());
    let mut triggered = BTreeSet::new();
    for case in ERROR_CASES {
        let dir = TempDir::new().expect("tempdir");
        let work = dir.path().join("work");
        fs::create_dir_all(&work).expect("create work folder");
        let todo = work.join("TODO.md");
        if let Some(body) = case.todo {
            fs::write(&todo, body).expect("write TODO.md");
        }
        if let Some(config) = case.config {
            fs::write(work.join("todo.toml"), config).expect("write todo.toml");
        }
        let register: PathBuf = if case.setup == Setup::RegisterFolderIsAFile {
            let blocker = work.join("blocker");
            fs::write(&blocker, "a file, not a folder").expect("write blocker");
            blocker.join("projects.json")
        } else {
            dir.path().join("register").join("projects.json")
        };

        let _lock = (case.setup == Setup::HeldWriteLock).then(|| hold_write_lock(&work));
        if case.setup == Setup::CommitOutsideFiles {
            commit_outside_files(&work);
        }
        if case.setup == Setup::UncommittedChange {
            uncommitted_change(&work);
        }
        for step in case.before {
            let out = case_command(&todo, &work, &register, step)
                .output()
                .expect("run setup command");
            assert!(
                out.status.success(),
                "{}: setup {step:?} failed: {}",
                case.code,
                stderr_text(&out)
            );
        }
        if case.setup == Setup::ReadOnly {
            set_read_only(&todo, true);
        }
        let out = case_command(&todo, &work, &register, case.args)
            .output()
            .expect("run todo");
        if case.setup == Setup::ReadOnly {
            set_read_only(&todo, false);
        }

        let expected = *table
            .get(case.code)
            .unwrap_or_else(|| panic!("{} is not in the table of docs/json.md", case.code));
        assert_eq!(
            out.status.code().map(i64::from),
            Some(expected),
            "{} with {:?}: docs/json.md gives exit {expected}; stdout: {}; stderr: {}",
            case.code,
            case.args,
            String::from_utf8_lossy(&out.stdout),
            stderr_text(&out)
        );
        let json = parse_json(&out.stdout);
        assert_eq!(json["error"]["code"], case.code, "{json}");
        triggered.insert(case.code);
    }

    // CHANGED_DURING_WRITE needs another process to change TODO.md while a write waits for its rename.
    // tests/lock_status.rs makes that happen with the test hooks and checks for exit 3.
    let elsewhere = ["CHANGED_DURING_WRITE"];
    for code in table.keys() {
        assert!(
            triggered.contains(code.as_str()) || elsewhere.contains(&code.as_str()),
            "no case in this test makes {code}, so its exit code is not checked"
        );
    }
}
