//! CLI tests for `always_in_scope` in `todo.toml` (R-SCOPE-11, from v1.12): files that every commit may
//! change. The commit check of `done --commit`, `set --commit` and the `done` operations of `apply`
//! never counts them as outside a task's files. The default is `DOSSIER/`, the folder of the `dossier`
//! tool; `[]` allows only `TODO.md` and the archive. A listed file that a task names in its own `files`
//! must still be committed (R-SCOPE-3). Every fixture is invented (TEST-4) and written into a temporary
//! folder: with its own git repository.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use serde_json::Value;
use tempfile::TempDir;

use common::{parse_json, read_text, run_todo, setup_proj, stderr_text, stdout_text, write_toml};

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

/// A TODO.md with T-001 already done at level 1, owned by alice, with `files: src/a.rs` and an old
/// commit, which `set --commit` replaces.
fn done_body() -> String {
    format!(
        "{MARKER}\n{FORMAT_LINE}\n## Queue\n\n### T-001 · Scoped task\n- status: done\n- owner: alice\n- priority: P1\n- difficulty: 1\n- files: src/a.rs\n- commit: 3b0ff82\n"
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

/// A project folder whose TODO.md is `text`. No git yet.
fn project_with_body(text: &str) -> Proj {
    let tmp = TempDir::new().expect("tempdir");
    let (home, work, todo) = setup_proj(&tmp, text);
    Proj {
        _tmp: tmp,
        home,
        work,
        todo,
    }
}

/// A project folder whose TODO.md holds T-001 at `difficulty`, naming `files` when given. No git yet.
fn project(difficulty: &str, files: Option<&str>) -> Proj {
    project_with_body(&body(difficulty, files))
}

/// Makes the project folder a repository whose first commit holds TODO.md and `src/a.rs`.
fn repo_with_first_commit(p: &Proj) {
    write(&p.work, "src/a.rs", "pub fn a() {}\n");
    git(&p.work, &["init", "-q"]);
    commit(&p.work, &["TODO.md", "src/a.rs"], "T-001: start");
}

/// Changes `src/a.rs`, the file of T-001, so that a commit has work in it.
fn change_src_a(p: &Proj) {
    write(&p.work, "src/a.rs", "pub fn a() { 1 }\n");
}

/// `todo --json done T-001 --agent alice` plus `extra`, run in the project folder.
fn done(p: &Proj, extra: &[&str]) -> Output {
    let mut args = vec!["--json", "done", "T-001", "--agent", "alice"];
    args.extend_from_slice(extra);
    run_todo(&p.home, &p.work, &args, &[("TODO_TEST_NOW", NOW)]).expect("run todo")
}

/// `todo set T-001 --agent alice --commit <value>` in the project folder.
fn set_commit(p: &Proj, value: &str) -> Output {
    run_todo(
        &p.home,
        &p.work,
        &["set", "T-001", "--agent", "alice", "--commit", value],
        &[("TODO_TEST_NOW", NOW)],
    )
    .expect("run todo")
}

/// Writes `ops` as JSON lines to `ops.jsonl` in the project folder and runs
/// `todo --json --agent alice apply ops.jsonl` there.
fn apply(p: &Proj, ops: &[String]) -> Output {
    write(&p.work, "ops.jsonl", &format!("{}\n", ops.join("\n")));
    run_todo(
        &p.home,
        &p.work,
        &["--json", "--agent", "alice", "apply", "ops.jsonl"],
        &[("TODO_TEST_NOW", NOW)],
    )
    .expect("run todo")
}

/// The `done` operation of T-001 for `commit`.
fn done_op(commit: &str) -> String {
    format!(r#"{{"op":"done","task":"T-001","commit":"{commit}"}}"#)
}

/// The `files_outside` of a refused command, sorted so that the order git lists them in does not matter.
fn files_outside(json: &Value) -> Vec<String> {
    let mut files: Vec<String> = json["error"]["files_outside"]
        .as_array()
        .expect("files_outside is a list")
        .iter()
        .map(|f| f.as_str().expect("a file name").to_string())
        .collect();
    files.sort();
    files
}

/// Asserts that `out` succeeded, naming its output when it did not.
fn assert_ok(out: &Output) {
    assert!(
        out.status.success(),
        "stdout: {}\nstderr: {}",
        stdout_text(out),
        stderr_text(out)
    );
}

/// Writes the files of a commit that holds the work of T-001 and the DOSSIER folder of the `dossier`
/// tool: `src/a.rs` and two DOSSIER files, one of them in a subfolder.
fn commit_with_dossier(p: &Proj) {
    change_src_a(p);
    write(&p.work, "DOSSIER/DEC-001.md", "# DEC-001\n");
    write(&p.work, "DOSSIER/.state/x.json", "{}\n");
    commit(
        &p.work,
        &["src/a.rs", "DOSSIER/DEC-001.md", "DOSSIER/.state/x.json"],
        "T-001: work",
    );
}

#[test]
fn the_dossier_folder_is_allowed_by_default() {
    let p = project("1", Some("src/a.rs"));
    repo_with_first_commit(&p);
    commit_with_dossier(&p);

    let out = done(&p, &["--commit", "HEAD"]);
    assert_ok(&out);
    let text = read_text(&p.todo);
    assert!(text.contains("- status: done\n"), "{text}");
    assert!(!text.contains("forced"), "{text}");
}

#[test]
fn an_empty_list_allows_only_todo_md_and_the_archive() {
    let p = project("1", Some("src/a.rs"));
    write_toml(&p.work, "always_in_scope = []\n");
    repo_with_first_commit(&p);
    commit_with_dossier(&p);
    let before = fs::read(&p.todo).expect("read TODO.md");

    let out = done(&p, &["--commit", "HEAD"]);
    assert_eq!(out.status.code(), Some(1), "{}", stdout_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "OUT_OF_SCOPE", "{json}");
    assert_eq!(
        files_outside(&json),
        ["DOSSIER/.state/x.json", "DOSSIER/DEC-001.md"],
        "{json}"
    );
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);

    // TODO.md and the archive file stay allowed: a commit of the work and of both passes.
    let archive = project("1", Some("src/a.rs"));
    write_toml(&archive.work, "always_in_scope = []\n");
    repo_with_first_commit(&archive);
    change_src_a(&archive);
    write(
        &archive.work,
        "TODO-archive.md",
        &format!("{MARKER}\n{FORMAT_LINE}\n"),
    );
    fs::write(&archive.todo, format!("{}\n", read_text(&archive.todo))).expect("rewrite TODO.md");
    commit(
        &archive.work,
        &["src/a.rs", "TODO-archive.md", "TODO.md"],
        "T-001: work",
    );
    let out = done(&archive, &["--commit", "HEAD"]);
    assert_ok(&out);
    assert!(read_text(&archive.todo).contains("- status: done\n"));
}

#[test]
fn a_named_file_is_allowed_and_others_are_not() {
    let first = project("1", Some("src/a.rs"));
    write_toml(&first.work, "always_in_scope = [\"CHANGELOG.md\"]\n");
    repo_with_first_commit(&first);
    change_src_a(&first);
    write(&first.work, "CHANGELOG.md", "# Changes\n");
    commit(&first.work, &["src/a.rs", "CHANGELOG.md"], "T-001: work");

    let out = done(&first, &["--commit", "HEAD"]);
    assert_ok(&out);
    assert!(read_text(&first.todo).contains("- status: done\n"));

    // The same kind of commit with a file that is not listed is refused, and only that file is named.
    let second = project("1", Some("src/a.rs"));
    write_toml(&second.work, "always_in_scope = [\"CHANGELOG.md\"]\n");
    repo_with_first_commit(&second);
    change_src_a(&second);
    write(&second.work, "CHANGELOG.md", "# Changes\n");
    write(&second.work, "other.txt", "not listed\n");
    commit(
        &second.work,
        &["src/a.rs", "CHANGELOG.md", "other.txt"],
        "T-001: work",
    );
    let before = fs::read(&second.todo).expect("read TODO.md");

    let out = done(&second, &["--commit", "HEAD"]);
    assert_eq!(out.status.code(), Some(1), "{}", stdout_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "OUT_OF_SCOPE", "{json}");
    assert_eq!(files_outside(&json), ["other.txt"], "{json}");
    assert_eq!(fs::read(&second.todo).expect("read TODO.md"), before);
}

#[test]
fn set_commit_and_apply_allow_them_too() {
    // `set --commit` on a done task: the DOSSIER file of the default list does not refuse it.
    let p = project_with_body(&done_body());
    repo_with_first_commit(&p);
    change_src_a(&p);
    write(&p.work, "DOSSIER/a.md", "# a\n");
    commit(&p.work, &["src/a.rs", "DOSSIER/a.md"], "T-001: work");

    let out = set_commit(&p, "HEAD");
    assert_ok(&out);
    assert!(
        !read_text(&p.todo).contains("3b0ff82"),
        "{}",
        read_text(&p.todo)
    );

    // `apply` of a `done` operation for the same kind of commit, in a second project.
    let second = project("1", Some("src/a.rs"));
    repo_with_first_commit(&second);
    change_src_a(&second);
    write(&second.work, "DOSSIER/a.md", "# a\n");
    commit(&second.work, &["src/a.rs", "DOSSIER/a.md"], "T-001: work");

    let out = apply(&second, &[done_op("HEAD")]);
    assert_ok(&out);
    assert!(read_text(&second.todo).contains("- status: done\n"));
}

#[test]
fn a_listed_file_must_still_be_committed() {
    // CHANGELOG.md is listed in always_in_scope and named in the task's own files: the scope lets it
    // through, but the task's files must still be committed as they are on disk (R-SCOPE-3).
    let p = project("1", Some("src/a.rs, CHANGELOG.md"));
    write_toml(&p.work, "always_in_scope = [\"CHANGELOG.md\"]\n");
    repo_with_first_commit(&p);
    change_src_a(&p);
    write(&p.work, "CHANGELOG.md", "# Changes\n");
    commit(&p.work, &["src/a.rs", "CHANGELOG.md"], "T-001: work");
    write(
        &p.work,
        "CHANGELOG.md",
        "# Changes, edited after the commit\n",
    );
    let before = fs::read(&p.todo).expect("read TODO.md");

    let out = done(&p, &["--commit", "HEAD"]);
    assert_eq!(out.status.code(), Some(1), "{}", stdout_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "UNCOMMITTED_CHANGES", "{json}");
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}
