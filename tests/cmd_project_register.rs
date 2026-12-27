//! CLI tests for the project register file: parallel writes, its place, its lock and a damaged file.

mod common;
#[path = "support/project.rs"]
mod project_support;

use common::{clean_todo_command, parse_json};
use project_support::{
    assert_json_error, assert_json_error_free, names_in, project_folder, register_in, run_project,
    todo_command,
};
use std::fs::{self, OpenOptions};
use std::path::PathBuf;
use std::process::{Child, Stdio};
use tempfile::TempDir;

#[test]
fn parallel_adds_lose_nothing() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let register = register_in(&tmp);

    let folders: Vec<PathBuf> = (0..20)
        .map(|i| project_folder(tmp.path(), &format!("project {i:02} Ärger")))
        .collect();
    let children: Vec<Child> = folders
        .iter()
        .enumerate()
        .map(|(i, folder)| {
            todo_command(&home, folder, &register)
                .args(["project", "add", "--name", &format!("p{i:02}")])
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .expect("spawn todo")
        })
        .collect();
    for child in children {
        let out = child.wait_with_output().expect("wait for todo");
        assert_json_error_free(&out, 0);
    }

    let mut names = names_in(&register);
    assert_eq!(names.len(), 20, "{names:?}");
    names.sort();
    names.dedup();
    assert_eq!(names.len(), 20, "every add must be kept: {names:?}");
}

#[test]
fn the_register_defaults_to_the_user_data_folder() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let renderer = project_folder(tmp.path(), "renderer");

    // `clean_todo_command` points LOCALAPPDATA and XDG_DATA_HOME into `home`, and TODO_REGISTER is
    // not set.
    let expected = if cfg!(windows) {
        home.join("local-appdata")
            .join("todo")
            .join("projects.json")
    } else {
        home.join("xdg-data").join("todo").join("projects.json")
    };
    let out = clean_todo_command(&home, &renderer)
        .args(["project", "add"])
        .output()
        .expect("run todo");
    assert_json_error_free(&out, 0);
    assert!(expected.is_file(), "register not at {}", expected.display());

    let out = clean_todo_command(&home, tmp.path())
        .args(["--json", "project", "list"])
        .output()
        .expect("run todo");
    let json = parse_json(&out.stdout);
    assert_eq!(json["data"]["register"], expected.display().to_string());
    assert_eq!(json["data"]["projects"][0]["name"], "renderer");
}

#[test]
fn a_register_that_another_todo_holds_is_busy_and_nothing_is_written() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let register = register_in(&tmp);
    fs::create_dir_all(register.parent().unwrap()).unwrap();
    let renderer = project_folder(tmp.path(), "renderer");

    // Another process holds the register's lock: take it here, as a second process would.
    let lock_path = register.with_file_name("projects.json.lock");
    let held = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&lock_path)
        .expect("open lock file");
    held.try_lock().expect("take the lock");

    let out = todo_command(&home, &renderer, &register)
        .env("TODO_TEST_LOCK_WAIT_MS", "200")
        .args(["--json", "project", "add"])
        .output()
        .expect("run todo");
    assert_json_error(&out, "BUSY", 3);
    assert!(!register.exists(), "a busy register must not be written");

    held.unlock().expect("release the lock");
    let out = run_project(&home, &renderer, &register, &["project", "add"]);
    assert_json_error_free(&out, 0);
    assert_eq!(names_in(&register), ["renderer"]);
}

#[test]
fn a_register_that_is_not_a_register_or_is_newer_is_refused_and_kept() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let register = register_in(&tmp);
    fs::create_dir_all(register.parent().unwrap()).unwrap();
    let renderer = project_folder(tmp.path(), "renderer");

    for (body, code, exit) in [
        ("not json at all", "UNSAFE_FILE", 4),
        (r#"{"format": 2, "projects": []}"#, "TOOL_TOO_OLD", 4),
    ] {
        fs::write(&register, body).unwrap();
        let out = run_project(&home, &renderer, &register, &["--json", "project", "list"]);
        assert_json_error(&out, code, exit);
        let out = run_project(&home, &renderer, &register, &["--json", "project", "add"]);
        assert_json_error(&out, code, exit);
        assert_eq!(
            fs::read_to_string(&register).unwrap(),
            body,
            "file must be kept"
        );
    }
}
