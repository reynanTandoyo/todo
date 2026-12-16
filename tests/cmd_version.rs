//! CLI tests for `todo version`, the same answer as `todo --version` (REL-7; GitHub issue 10).

mod common;

use tempfile::TempDir;

use common::{parse_json, run_in, stderr_text, stdout_text};

#[test]
fn version_prints_what_dash_dash_version_prints() {
    let tmp = TempDir::new().unwrap();
    let out = run_in(tmp.path(), &["version"]);
    assert!(out.status.success(), "{}", stderr_text(&out));
    let flag = run_in(tmp.path(), &["--version"]);
    assert_eq!(stdout_text(&out), stdout_text(&flag));
    assert!(
        stdout_text(&out).starts_with("todo "),
        "{}",
        stdout_text(&out)
    );
}

#[test]
fn version_json_carries_the_version_and_the_commit() {
    let tmp = TempDir::new().unwrap();
    let out = run_in(tmp.path(), &["version", "--json"]);
    assert!(out.status.success(), "{}", stderr_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["schema"], "todo.version.v1");
    assert_eq!(json["data"]["version"], env!("CARGO_PKG_VERSION"));
    assert!(json["data"]["commit"].is_string(), "{json}");
}
