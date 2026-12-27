//! CLI tests for the commit check of `done --commit` and of the `done` operations of `apply`
//! (R-SCOPE-2, NFR-5). A commit inside the files of the task finishes it; a commit that changed a file
//! outside them refuses `done` (`OUT_OF_SCOPE`) unless `--force`, which notes the files; a task at the
//! lowest level that names files needs its commit while git is there (`MISSING_FIELD`). `apply`
//! refuses its whole batch in the same cases. Every fixture is invented and written into a temporary
//! folder: with its own git repository, or, for a folder outside any repository, with none.

mod common;
#[path = "support/done_scope.rs"]
mod done_scope_support;
#[path = "support/git.rs"]
mod git_support;

use common::{parse_json, read_text, run_todo, write_toml};
use done_scope_support::{
    FORMAT_LINE, MARKER, NOW, body, done, done_in, project, repo_with_first_commit,
};
use git_support::{commit, first_commit, git, write};
use serde_json::json;
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

#[test]
fn a_commit_inside_the_files_finishes_the_task() {
    let p = project("1", Some("src/"));
    repo_with_first_commit(&p);
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    write(
        &p.work,
        "TODO-archive.md",
        &format!("{MARKER}\n{FORMAT_LINE}\n"),
    );
    fs::write(&p.todo, format!("{}\n", read_text(&p.todo))).expect("rewrite TODO.md");
    // TODO.md and the archive file may change in the commit as well (R-SCOPE-2).
    commit(
        &p.work,
        &["src/b.rs", "TODO.md", "TODO-archive.md"],
        "T-001: work",
    );

    let out = done(&p, &["--commit", "HEAD"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(read_text(&p.todo).contains("- status: done\n"));
}

#[test]
fn a_folder_written_without_a_slash_covers_its_files() {
    // GitHub issue 14: `files` names a folder without the trailing slash, so a commit there is inside.
    let p = project("1", Some("crates/example/src/host"));
    repo_with_first_commit(&p);
    write(
        &p.work,
        "crates/example/src/host/construction.rs",
        "pub fn construction() {}\n",
    );
    commit(
        &p.work,
        &["crates/example/src/host/construction.rs"],
        "T-001: work",
    );

    let out = done(&p, &["--commit", "HEAD"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(read_text(&p.todo).contains("- status: done\n"));
}

#[test]
fn a_commit_outside_the_files_refuses_done_and_names_the_file() {
    let p = project("1", Some("src/"));
    repo_with_first_commit(&p);
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    write(&p.work, "other.txt", "outside the task\n");
    commit(&p.work, &["src/b.rs", "other.txt"], "T-001: work");
    let before = fs::read(&p.todo).expect("read TODO.md");

    let out = done(&p, &["--commit", "HEAD"]);
    assert_eq!(out.status.code(), Some(1));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "OUT_OF_SCOPE", "{json}");
    assert_eq!(
        json["error"]["files_outside"],
        json!(["other.txt"]),
        "{json}"
    );
    assert!(
        json["error"]["message"]
            .as_str()
            .is_some_and(|m| m.contains("other.txt")),
        "{json}"
    );
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}

#[test]
fn force_finishes_the_task_and_notes_the_files_outside() {
    let p = project("1", Some("src/"));
    repo_with_first_commit(&p);
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    write(&p.work, "other.txt", "outside the task\n");
    commit(&p.work, &["src/b.rs", "other.txt"], "T-001: work");

    let out = done(&p, &["--commit", "HEAD", "--force"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = read_text(&p.todo);
    assert!(text.contains("- status: done\n"), "{text}");
    assert!(
        text.contains("- note (2026-11-15, alice): forced done outside files: other.txt\n"),
        "{text}"
    );
}

#[test]
fn a_rename_inside_the_files_passes() {
    let p = project("1", Some("src/"));
    repo_with_first_commit(&p);
    git(&p.work, &["mv", "src/a.rs", "src/c.rs"]);
    git(&p.work, &["commit", "-q", "-m", "T-001: rename"]);

    let out = done(&p, &["--commit", "HEAD"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn a_rename_out_of_the_files_is_refused_for_its_new_path() {
    let p = project("1", Some("src/"));
    repo_with_first_commit(&p);
    write(&p.work, "other/.keep", "");
    git(&p.work, &["mv", "src/a.rs", "other/c.rs"]);
    git(&p.work, &["commit", "-q", "-m", "T-001: move"]);

    // The old path lies inside the files, so only the new path is outside.
    let out = done(&p, &["--commit", "HEAD"]);
    assert_eq!(out.status.code(), Some(1));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "OUT_OF_SCOPE", "{json}");
    assert_eq!(
        json["error"]["files_outside"],
        json!(["other/c.rs"]),
        "{json}"
    );
}

#[test]
fn a_merge_commit_is_compared_with_its_first_parent() {
    let p = project("1", Some("src/"));
    repo_with_first_commit(&p);
    git(&p.work, &["checkout", "-q", "-b", "side"]);
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    commit(&p.work, &["src/b.rs"], "T-001: side work");
    git(&p.work, &["checkout", "-q", "-"]);
    write(&p.work, "other.txt", "changed on the main line\n");
    commit(&p.work, &["other.txt"], "T-002: main line");
    git(
        &p.work,
        &["merge", "-q", "--no-ff", "-m", "T-001: merge side", "side"],
    );

    // Against the first parent the merge brings in src/b.rs only; other.txt is already there.
    let out = done(&p, &["--commit", "HEAD"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn a_task_without_files_is_not_checked() {
    let p = project("1", None);
    repo_with_first_commit(&p);
    write(&p.work, "other.txt", "outside any task\n");
    commit(&p.work, &["other.txt"], "T-001: elsewhere");

    let out = done(&p, &["--commit", "HEAD"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn a_task_above_the_lowest_level_needs_no_commit() {
    let p = project("3", Some("src/"));
    repo_with_first_commit(&p);

    let out = done(&p, &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn a_lowest_level_task_with_files_needs_its_commit_while_git_is_there() {
    let p = project("1", Some("src/"));
    repo_with_first_commit(&p);
    let before = fs::read(&p.todo).expect("read TODO.md");

    let out = done(&p, &[]);
    assert_eq!(out.status.code(), Some(1));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "MISSING_FIELD", "{json}");
    assert!(
        json["error"]["message"]
            .as_str()
            .is_some_and(|m| m.contains("--commit HEAD")),
        "{json}"
    );
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);

    // --force does not override the rule (R-SCOPE-2).
    let forced = done(&p, &["--force"]);
    assert_eq!(forced.status.code(), Some(1));
    assert_eq!(parse_json(&forced.stdout)["error"]["code"], "MISSING_FIELD");
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}

#[test]
fn the_target_level_decides_which_task_needs_its_commit() {
    // By default the target is level 1, so a level-2 task needs no commit (R-SCOPE-2, R-DETAIL-2).
    let by_default = project("2", Some("src/"));
    repo_with_first_commit(&by_default);
    let out = done(&by_default, &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );

    // With target_difficulty = "2", the same task is at the target and needs its commit.
    let raised = project("2", Some("src/"));
    write_toml(&raised.work, "target_difficulty = \"2\"\n");
    repo_with_first_commit(&raised);
    let before = fs::read(&raised.todo).expect("read TODO.md");
    let out = done(&raised, &[]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(parse_json(&out.stdout)["error"]["code"], "MISSING_FIELD");
    assert_eq!(fs::read(&raised.todo).expect("read TODO.md"), before);
}

#[test]
fn a_folder_without_git_needs_no_commit_and_checks_nothing() {
    let p = project("1", Some("src/"));

    let out = done(&p, &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn without_git_on_path_the_commit_is_taken_as_given() {
    let p = project("1", Some("src/"));
    repo_with_first_commit(&p);
    write(&p.work, "other.txt", "outside the task\n");
    commit(&p.work, &["other.txt"], "T-001: elsewhere");

    let out = run_todo(
        &p.home,
        &p.work,
        &[
            "--json", "done", "T-001", "--agent", "alice", "--commit", "cafebabe",
        ],
        &[("PATH", ""), ("TODO_TEST_NOW", NOW)],
    )
    .expect("run todo");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(read_text(&p.todo).contains("- commit: cafebabe\n"));
}

#[test]
fn file_names_with_spaces_and_letters_outside_ascii_are_compared_as_written() {
    let p = project("1", Some("src/my notes/, src/café.md"));
    repo_with_first_commit(&p);
    write(&p.work, "src/my notes/first draft.md", "inside\n");
    write(&p.work, "src/café.md", "inside\n");
    commit(
        &p.work,
        &["src/my notes/first draft.md", "src/café.md"],
        "T-001: notes",
    );

    let out = done(&p, &["--commit", "HEAD"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn a_file_outside_with_spaces_and_letters_is_named_as_written() {
    let p = project("1", Some("src/"));
    repo_with_first_commit(&p);
    write(&p.work, "other dir/ü notes.txt", "outside\n");
    commit(&p.work, &["other dir/ü notes.txt"], "T-001: elsewhere");

    let out = done(&p, &["--commit", "HEAD"]);
    assert_eq!(out.status.code(), Some(1));
    let json = parse_json(&out.stdout);
    assert_eq!(
        json["error"]["files_outside"],
        json!(["other dir/ü notes.txt"]),
        "{json}"
    );
}

/// A repository whose root holds a folder `proj` with TODO.md, so TODO.md's folder is not the
/// repository's top. Returns `(tempdir, home, folder of TODO.md)`.
fn nested_project(difficulty: &str, files: &str) -> (TempDir, PathBuf, PathBuf) {
    let tmp = TempDir::new().expect("tempdir");
    let home = tmp.path().join("home");
    let repo = tmp.path().join("repo");
    let proj = repo.join("proj");
    fs::create_dir_all(&home).expect("create home");
    write(&proj, "TODO.md", &body(difficulty, Some(files)));
    write(&proj, "src/a.rs", "pub fn a() {}\n");
    first_commit(&repo, &["proj/TODO.md", "proj/src/a.rs"], "T-001: start");
    (tmp, home, proj)
}

#[test]
fn paths_are_relative_to_the_folder_of_todo_md_inside_a_larger_repository() {
    let (tmp, home, proj) = nested_project("1", "src/");
    let repo = tmp.path().join("repo");
    write(&proj, "src/b.rs", "pub fn b() {}\n");
    write(&repo, "other/x.txt", "outside the task\n");
    commit(&repo, &["proj/src/b.rs", "other/x.txt"], "T-001: work");

    let out = run_todo(
        &home,
        &proj,
        &[
            "--json", "done", "T-001", "--agent", "alice", "--commit", "HEAD",
        ],
        &[("TODO_TEST_NOW", NOW)],
    )
    .expect("run todo");
    assert_eq!(out.status.code(), Some(1));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "OUT_OF_SCOPE", "{json}");
    assert_eq!(
        json["error"]["files_outside"],
        json!(["../other/x.txt"]),
        "{json}"
    );
}

#[test]
fn a_commit_inside_the_folder_of_todo_md_passes_inside_a_larger_repository() {
    let (tmp, home, proj) = nested_project("1", "src/");
    let repo = tmp.path().join("repo");
    write(&proj, "src/b.rs", "pub fn b() {}\n");
    commit(&repo, &["proj/src/b.rs"], "T-001: work");

    let out = run_todo(
        &home,
        &proj,
        &[
            "--json", "done", "T-001", "--agent", "alice", "--commit", "HEAD",
        ],
        &[("TODO_TEST_NOW", NOW)],
    )
    .expect("run todo");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn from_a_subfolder_the_files_are_named_from_the_folder_of_todo_md() {
    let p = project("1", Some("src/"));
    repo_with_first_commit(&p);
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    write(&p.work, "other.txt", "outside the task\n");
    commit(&p.work, &["src/b.rs", "other.txt"], "T-001: work");
    let before = fs::read(&p.todo).expect("read TODO.md");

    // Run in the subfolder `src`: git is asked there, but the paths name the files from the folder
    // of TODO.md, so `other.txt` is named as it is written and not as `../other.txt`.
    let out = done_in(&p, &p.work.join("src"), &["--commit", "HEAD"]);
    assert_eq!(out.status.code(), Some(1));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "OUT_OF_SCOPE", "{json}");
    assert_eq!(
        json["error"]["files_outside"],
        json!(["other.txt"]),
        "{json}"
    );
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}

#[test]
fn from_a_subfolder_a_commit_inside_the_files_finishes_the_task() {
    let p = project("1", Some("src/"));
    repo_with_first_commit(&p);
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    commit(&p.work, &["src/b.rs"], "T-001: work");

    let out = done_in(&p, &p.work.join("src"), &["--commit", "HEAD"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(read_text(&p.todo).contains("- status: done\n"));
}

#[test]
fn a_commit_name_is_kept_as_given_in_a_folder_outside_any_repository() {
    // No `git init`: the temporary folder lies outside every repository, so git cannot check the name.
    let p = project("3", None);

    let out = done(&p, &["--commit", "cafebabe"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(read_text(&p.todo).contains("- commit: cafebabe\n"));
}

#[test]
fn head_is_refused_in_a_folder_outside_any_repository_and_todo_md_is_left_alone() {
    // HEAD names a commit only inside a repository, so without one it is an unknown commit.
    let p = project("3", None);
    let before = fs::read(&p.todo).expect("read TODO.md");

    let out = done(&p, &["--commit", "HEAD"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(parse_json(&out.stdout)["error"]["code"], "BAD_VALUE");
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}

#[test]
fn an_unknown_commit_inside_a_repository_is_refused_and_todo_md_is_left_alone() {
    // Inside a repository git knows every commit, so a name it does not know is an unknown commit.
    let p = project("3", None);
    repo_with_first_commit(&p);
    let before = fs::read(&p.todo).expect("read TODO.md");

    let out = done(&p, &["--commit", "deadbeef12"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(parse_json(&out.stdout)["error"]["code"], "BAD_VALUE");
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}
