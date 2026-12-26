//! CLI tests for the refusal of `done --commit` about files that a later commit changed (R-SCOPE-8,
//! with R-SCOPE-3). A file that is as `HEAD` holds it was changed by a later commit, and the message
//! names the newest such commit; a file that differs from `HEAD` is still an uncommitted change, and
//! when both kinds come together the message has both parts. `--force` notes the later commit. Each
//! refusal leaves TODO.md byte-identical (TEST-4). Every fixture is invented and written into a
//! temporary folder with its own git repository.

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

/// A TODO.md with one open task, T-001, at the level `difficulty` (`1` to `5`, R-LEVEL-1), naming
/// `files` when given.
fn body(difficulty: &str, files: Option<&str>) -> String {
    let mut text = format!(
        "{MARKER}\n{FORMAT_LINE}\n## Queue\n\n### T-001 · Scoped task\n- status: open\n- owner: —\n- priority: P1\n- difficulty: {difficulty}\n"
    );
    if let Some(files) = files {
        text.push_str(&format!("- files: {files}\n"));
    }
    text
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

/// The short hash of `rev` in `dir`, as `done` writes it into TODO.md.
fn short_hash(dir: &Path, rev: &str) -> String {
    git(dir, &["rev-parse", "--short", rev])
}

struct Proj {
    _tmp: TempDir,
    home: PathBuf,
    work: PathBuf,
    todo: PathBuf,
}

/// A project folder whose TODO.md holds T-001 at `difficulty`, naming `files` when given. No git yet.
fn project(difficulty: &str, files: Option<&str>) -> Proj {
    let tmp = TempDir::new().expect("tempdir");
    let (home, work, todo) = setup_proj(&tmp, &body(difficulty, files));
    Proj {
        _tmp: tmp,
        home,
        work,
        todo,
    }
}

/// Makes the project folder a repository whose first commit holds TODO.md and `src/a.rs`.
fn repo_with_first_commit(p: &Proj) {
    write(&p.work, "src/a.rs", "pub fn a() {}\n");
    git(&p.work, &["init", "-q"]);
    commit(&p.work, &["TODO.md", "src/a.rs"], "T-001: start");
}

/// `todo --json done T-001 --agent alice` plus `extra`, run in the project folder.
fn done(p: &Proj, extra: &[&str]) -> Output {
    let mut args = vec!["--json", "done", "T-001", "--agent", "alice"];
    args.extend_from_slice(extra);
    run_todo(&p.home, &p.work, &args, &[("TODO_TEST_NOW", NOW)]).expect("run todo")
}

#[test]
fn a_later_commit_is_named() {
    let p = project("1", Some("src/a.rs, src/b.rs"));
    repo_with_first_commit(&p);
    let first = short_hash(&p.work, "HEAD");
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    commit(&p.work, &["src/b.rs"], "T-001: second");
    let second = short_hash(&p.work, "HEAD");
    let before = fs::read(&p.todo).expect("read TODO.md");

    let out = done(&p, &["--commit", first.as_str()]);
    assert_eq!(out.status.code(), Some(1));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "UNCOMMITTED_CHANGES", "{json}");
    let message = json["error"]["message"].as_str().expect("error message");
    assert!(message.contains(&format!("src/b.rs ({second})")), "{json}");
    assert!(message.contains("second --commit"), "{json}");
    assert!(
        !message.contains("commit them and run done again"),
        "{json}"
    );
    assert_eq!(
        json["error"]["later_commits"],
        json!([{"file": "src/b.rs", "commit": second}]),
        "{json}"
    );
    assert_eq!(
        json["error"]["files_uncommitted"],
        json!(["src/b.rs"]),
        "{json}"
    );
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}

#[test]
fn naming_the_later_commit_too_finishes_the_task() {
    let p = project("1", Some("src/a.rs, src/b.rs"));
    repo_with_first_commit(&p);
    let first = short_hash(&p.work, "HEAD");
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    commit(&p.work, &["src/b.rs"], "T-001: second");
    let second = short_hash(&p.work, "HEAD");

    let out = done(
        &p,
        &["--commit", first.as_str(), "--commit", second.as_str()],
    );
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = read_text(&p.todo);
    assert!(text.contains("- status: done\n"), "{text}");
    assert!(
        text.contains(&format!("- commit: {first}, {second}\n")),
        "{text}"
    );
}

#[test]
fn an_uncommitted_change_is_reported_as_before() {
    let p = project("1", Some("src/a.rs, src/b.rs"));
    repo_with_first_commit(&p);
    write(&p.work, "src/a.rs", "pub fn a() { changed }\n");
    let before = fs::read(&p.todo).expect("read TODO.md");

    let out = done(&p, &["--commit", "HEAD"]);
    assert_eq!(out.status.code(), Some(1));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "UNCOMMITTED_CHANGES", "{json}");
    let message = json["error"]["message"].as_str().expect("error message");
    assert!(
        message.contains("commit them and run done again with --commit HEAD"),
        "{json}"
    );
    assert!(json["error"].get("later_commits").is_none(), "{json}");
    assert_eq!(
        json["error"]["files_uncommitted"],
        json!(["src/a.rs"]),
        "{json}"
    );
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}

#[test]
fn both_kinds_are_told_apart() {
    let p = project("1", Some("src/a.rs, src/b.rs"));
    repo_with_first_commit(&p);
    let first = short_hash(&p.work, "HEAD");
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    commit(&p.work, &["src/b.rs"], "T-001: second");
    let second = short_hash(&p.work, "HEAD");
    // src/a.rs is changed on disk and not committed: it differs from HEAD too.
    write(&p.work, "src/a.rs", "pub fn a() { changed }\n");
    let before = fs::read(&p.todo).expect("read TODO.md");

    let out = done(&p, &["--commit", first.as_str()]);
    assert_eq!(out.status.code(), Some(1));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "UNCOMMITTED_CHANGES", "{json}");
    let message = json["error"]["message"].as_str().expect("error message");
    assert!(
        message.contains("commit them and run done again with --commit HEAD"),
        "{json}"
    );
    assert!(message.contains(&format!("src/b.rs ({second})")), "{json}");
    assert!(message.contains("second --commit"), "{json}");

    let mut listed: Vec<String> = json["error"]["files_uncommitted"]
        .as_array()
        .expect("files_uncommitted")
        .iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    listed.sort();
    assert_eq!(listed, ["src/a.rs", "src/b.rs"], "{json}");
    assert_eq!(
        json["error"]["later_commits"],
        json!([{"file": "src/b.rs", "commit": second}]),
        "{json}"
    );
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}

#[test]
fn the_newest_later_commit_is_named() {
    let p = project("1", Some("src/a.rs, src/b.rs"));
    repo_with_first_commit(&p);
    let first = short_hash(&p.work, "HEAD");
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    commit(&p.work, &["src/b.rs"], "T-001: second");
    let older = short_hash(&p.work, "HEAD");
    write(&p.work, "src/b.rs", "pub fn b() { later }\n");
    commit(&p.work, &["src/b.rs"], "T-001: third");
    let newer = short_hash(&p.work, "HEAD");
    assert_ne!(older, newer);
    let before = fs::read(&p.todo).expect("read TODO.md");

    let out = done(&p, &["--commit", first.as_str()]);
    assert_eq!(out.status.code(), Some(1));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "UNCOMMITTED_CHANGES", "{json}");
    let message = json["error"]["message"].as_str().expect("error message");
    assert!(message.contains(&format!("src/b.rs ({newer})")), "{json}");
    assert!(!message.contains(&format!("({older})")), "{json}");
    assert_eq!(
        json["error"]["later_commits"],
        json!([{"file": "src/b.rs", "commit": newer}]),
        "{json}"
    );
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}

#[test]
fn a_file_name_with_spaces_and_letters_outside_ascii_is_found() {
    let p = project("1", Some("src/a.rs, src/b.rs, src/größe b.txt"));
    repo_with_first_commit(&p);
    let first = short_hash(&p.work, "HEAD");
    write(&p.work, "src/größe b.txt", "added by a later commit\n");
    commit(&p.work, &["src/größe b.txt"], "T-001: second");
    let second = short_hash(&p.work, "HEAD");
    let before = fs::read(&p.todo).expect("read TODO.md");

    let out = done(&p, &["--commit", first.as_str()]);
    assert_eq!(out.status.code(), Some(1));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "UNCOMMITTED_CHANGES", "{json}");
    let message = json["error"]["message"].as_str().expect("error message");
    assert!(
        message.contains(&format!("src/größe b.txt ({second})")),
        "{json}"
    );
    assert_eq!(
        json["error"]["later_commits"],
        json!([{"file": "src/größe b.txt", "commit": second}]),
        "{json}"
    );
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}

#[test]
fn force_notes_the_later_commit() {
    let p = project("1", Some("src/a.rs, src/b.rs"));
    repo_with_first_commit(&p);
    let first = short_hash(&p.work, "HEAD");
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    commit(&p.work, &["src/b.rs"], "T-001: second");
    let second = short_hash(&p.work, "HEAD");

    let out = done(&p, &["--commit", first.as_str(), "--force"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = read_text(&p.todo);
    assert!(text.contains("- status: done\n"), "{text}");
    assert!(
        text.contains(&format!(
            "- note (2026-11-15, alice): forced done with files changed in later commits: src/b.rs ({second})\n"
        )),
        "{text}"
    );
}
