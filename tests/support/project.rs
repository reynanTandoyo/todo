//! Helpers for the tests of the project register.
#![allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use crate::common::{FIXTURE_MARKER, clean_todo_command, parse_json, stderr_text, stdout_text};
use serde_json::Value;
use std::fs::{self};
use std::path::{Path, PathBuf};
use std::process::Output;
use tempfile::TempDir;

/// The invented `TODO.md` that every project folder of these tests holds.
pub fn project_body() -> String {
    format!(
        "{FIXTURE_MARKER}\n<!-- todo-format: 2 -->\n<!-- todo-tool: 0.6.0 -->\n# Fixture\n\n## Tasks\n\n### T-001 · First task\n- status: open\n- owner: —\n- priority: P1\n"
    )
}

/// Creates `<base>/<name>` with a `TODO.md` in it and returns the folder.
pub fn project_folder(base: &Path, name: &str) -> PathBuf {
    let dir = base.join(name);
    fs::create_dir_all(&dir).expect("create project folder");
    fs::write(dir.join("TODO.md"), project_body()).expect("write TODO.md");
    dir
}

/// The register file of a test: `<tmp>/register/projects.json`. Its folder does not exist yet.
pub fn register_in(tmp: &TempDir) -> PathBuf {
    tmp.path().join("register").join("projects.json")
}

/// A `todo` command in `dir` with `TODO_REGISTER` set to `register`.
pub fn todo_command(home: &Path, dir: &Path, register: &Path) -> std::process::Command {
    let mut cmd = clean_todo_command(home, dir);
    cmd.env("TODO_REGISTER", register);
    cmd
}

/// Runs `todo args` in `dir` against `register`.
pub fn run_project(home: &Path, dir: &Path, register: &Path, args: &[&str]) -> Output {
    todo_command(home, dir, register)
        .args(args)
        .output()
        .expect("run todo")
}

/// Parses the register file on disk.
pub fn read_register_json(register: &Path) -> Value {
    let text = fs::read_to_string(register).expect("read register");
    serde_json::from_str(&text).expect("register is JSON")
}

/// The project names in the register file, in order.
pub fn names_in(register: &Path) -> Vec<String> {
    read_register_json(register)["projects"]
        .as_array()
        .expect("projects array")
        .iter()
        .map(|p| p["name"].as_str().expect("name").to_owned())
        .collect()
}

/// Asserts that `output` failed with `code` and exit status `exit`, and returns its JSON error.
pub fn assert_json_error(output: &Output, code: &str, exit: i32) -> Value {
    assert_eq!(
        output.status.code(),
        Some(exit),
        "stdout: {}\nstderr: {}",
        stdout_text(output),
        stderr_text(output)
    );
    let json = parse_json(&output.stdout);
    assert_eq!(json["ok"], false, "{json}");
    assert_eq!(json["error"]["code"], code, "{json}");
    json
}

/// Asserts that `output` failed with exit status `exit`, without looking at its JSON.
pub fn assert_json_error_free(output: &Output, exit: i32) {
    assert_eq!(
        output.status.code(),
        Some(exit),
        "stdout: {}\nstderr: {}",
        stdout_text(output),
        stderr_text(output)
    );
}
