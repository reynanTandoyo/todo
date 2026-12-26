//! CLI tests for `done --commit` with several commits (R-SCOPE-8): the files of all the commits are
//! checked together with the task's `files`, the `commit` field records every commit in the order
//! given, and a reopened task uses the commits it recorded (R-WRITE-21). Every fixture is invented
//! and written into a temporary folder with its own git repository (TEST-4).

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use serde_json::json;
use tempfile::TempDir;

use common::{parse_json, read_text, run_todo, setup_proj};

const MARKER: &str = "<!-- TEST FIXTURE: invented data, not a real task list -->";

/// The clock of the notes that `done` writes.
const NOW: &str = "2026-11-15T14:30:00+01:00";

/// The format line of the fixtures: format 3, the current one (`docs/format.md` §18).
const FORMAT_LINE: &str = "<!-- todo-format: 3 -->";

/// A TODO.md with one open task, T-001, at level 1, which names `src/a.rs` and `src/b.rs`.
fn body() -> String {
    format!(
        "{MARKER}\n{FORMAT_LINE}\n## Queue\n\n### T-001 · Scoped task\n- status: open\n- owner: —\n- priority: P1\n- difficulty: 1\n- files: src/a.rs, src/b.rs\n"
    )
}

/// Runs git in `dir` as an invented author, with the developer's configuration out of the way.
fn git(dir: &Path, args: &[&str]) -> String {
    let out = common::git_command()
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", dir.join("no-such-gitconfig"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args([
            "-c",
            "user.name=Test User",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
        ])
        .args(args)
        .output()
        .expect("run git");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Writes `text` to `dir/rel`, making the folders it needs.
fn write(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create folder");
    }
    fs::write(path, text).expect("write file");
}

/// Stages `paths` and commits them with `message`.
fn commit(dir: &Path, paths: &[&str], message: &str) {
    let mut add = vec!["add", "--"];
    add.extend_from_slice(paths);
    git(dir, &add);
    git(dir, &["commit", "-q", "-m", message]);
}

struct Proj {
    _tmp: TempDir,
    home: PathBuf,
    work: PathBuf,
    todo: PathBuf,
}

/// A project folder whose TODO.md holds T-001 as [`body`] describes. No git yet.
fn project() -> Proj {
    let tmp = TempDir::new().expect("tempdir");
    let (home, work, todo) = setup_proj(&tmp, &body());
    Proj {
        _tmp: tmp,
        home,
        work,
        todo,
    }
}

/// Makes the project folder a repository whose first commit holds TODO.md and nothing else.
fn repo(p: &Proj) {
    git(&p.work, &["init", "-q"]);
    commit(&p.work, &["TODO.md"], "start the list");
}

/// Two commits, one for each file: `src/a.rs` in the first, `src/b.rs` in the second. Returns their
/// short hashes, the first commit and the newest one.
fn two_commits(p: &Proj) -> (String, String) {
    write(&p.work, "src/a.rs", "pub fn a() {}\n");
    commit(&p.work, &["src/a.rs"], "T-001: fix a");
    let first = git(&p.work, &["rev-parse", "--short", "HEAD"]);
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    commit(&p.work, &["src/b.rs"], "T-001: fix b");
    let second = git(&p.work, &["rev-parse", "--short", "HEAD"]);
    (first, second)
}

/// `todo --json done T-001 --agent alice` plus `extra`, run in the project folder.
fn done(p: &Proj, extra: &[&str]) -> Output {
    let mut args = vec!["--json", "done", "T-001", "--agent", "alice"];
    args.extend_from_slice(extra);
    run_todo(&p.home, &p.work, &args, &[("TODO_TEST_NOW", NOW)]).expect("run todo")
}

/// `todo --json` plus `args`, run in the project folder.
fn todo_json(p: &Proj, args: &[&str]) -> Output {
    let mut all = vec!["--json"];
    all.extend_from_slice(args);
    run_todo(&p.home, &p.work, &all, &[("TODO_TEST_NOW", NOW)]).expect("run todo")
}

/// The `- commit:` line of TODO.md, or an empty text when there is none.
fn commit_line(text: &str) -> String {
    text.lines()
        .find(|line| line.starts_with("- commit: "))
        .unwrap_or_default()
        .to_string()
}

#[test]
fn both_commits_are_checked_and_recorded() {
    let p = project();
    repo(&p);
    let (first, second) = two_commits(&p);

    let out = done(&p, &["--commit", first.as_str(), "--commit", "HEAD"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let text = read_text(&p.todo);
    assert!(text.contains("- status: done\n"), "{text}");
    assert_eq!(commit_line(&text), format!("- commit: {first}, {second}"));
}

#[test]
fn a_comma_separates_commits_too() {
    let p = project();
    repo(&p);
    let (first, second) = two_commits(&p);
    let both = format!("{first},HEAD");

    let out = done(&p, &["--commit", both.as_str()]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert_eq!(
        commit_line(&read_text(&p.todo)),
        format!("- commit: {first}, {second}")
    );
}

#[test]
fn the_order_does_not_matter_for_the_check() {
    let p = project();
    repo(&p);
    let (first, second) = two_commits(&p);

    // The newer commit comes first: the check gives the same answer, and the field keeps the order.
    let out = done(&p, &["--commit", "HEAD", "--commit", first.as_str()]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    assert_eq!(
        commit_line(&read_text(&p.todo)),
        format!("- commit: {second}, {first}")
    );
}

#[test]
fn a_file_outside_in_the_first_commit_is_refused() {
    let p = project();
    repo(&p);
    write(&p.work, "src/a.rs", "pub fn a() {}\n");
    write(&p.work, "outside.txt", "outside the task\n");
    commit(&p.work, &["src/a.rs", "outside.txt"], "T-001: fix a");
    let first = git(&p.work, &["rev-parse", "--short", "HEAD"]);
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    commit(&p.work, &["src/b.rs"], "T-001: fix b");
    let before = fs::read(&p.todo).expect("read TODO.md");

    let out = done(&p, &["--commit", first.as_str(), "--commit", "HEAD"]);
    assert_eq!(out.status.code(), Some(1));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "OUT_OF_SCOPE", "{json}");
    assert_eq!(
        json["error"]["files_outside"],
        json!(["outside.txt"]),
        "{json}"
    );
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}

#[test]
fn an_unknown_commit_in_the_list_is_refused() {
    let p = project();
    repo(&p);
    let (first, _second) = two_commits(&p);
    let before = fs::read(&p.todo).expect("read TODO.md");

    let out = done(&p, &["--commit", first.as_str(), "--commit", "ffffffff"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(parse_json(&out.stdout)["error"]["code"], "BAD_VALUE");
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}

#[test]
fn an_uncommitted_change_is_refused_with_several_commits() {
    let p = project();
    repo(&p);
    let (first, _second) = two_commits(&p);
    // A file of the newest commit changes on disk after it was made.
    write(&p.work, "src/b.rs", "pub fn b() { changed }\n");
    let before = fs::read(&p.todo).expect("read TODO.md");

    let out = done(&p, &["--commit", first.as_str(), "--commit", "HEAD"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(
        parse_json(&out.stdout)["error"]["code"],
        "UNCOMMITTED_CHANGES"
    );
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}

#[test]
fn a_reopened_task_uses_its_recorded_commits() {
    let p = project();
    repo(&p);
    let (first, second) = two_commits(&p);

    let out = done(&p, &["--commit", first.as_str(), "--commit", "HEAD"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );

    let reopen = todo_json(
        &p,
        &[
            "reopen",
            "T-001",
            "--note",
            "regression found",
            "--agent",
            "alice",
        ],
    );
    assert!(
        reopen.status.success(),
        "{}",
        String::from_utf8_lossy(&reopen.stdout)
    );
    let claim = todo_json(&p, &["claim", "T-001", "--agent", "alice"]);
    assert!(
        claim.status.success(),
        "{}",
        String::from_utf8_lossy(&claim.stdout)
    );

    // Without --commit the task keeps both commits it recorded (R-WRITE-21).
    let again = done(&p, &[]);
    assert!(
        again.status.success(),
        "{}",
        String::from_utf8_lossy(&again.stdout)
    );
    let text = read_text(&p.todo);
    assert!(text.contains("- status: done\n"), "{text}");
    assert_eq!(commit_line(&text), format!("- commit: {first}, {second}"));
}
