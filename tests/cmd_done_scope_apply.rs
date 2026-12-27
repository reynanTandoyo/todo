//! CLI tests for the commit scope check in `todo apply`, the order of the checks of `done` and `apply`,
//! and the count of many files outside the task (T-158, T-173, T-174; R-SCOPE-2, R-SCOPE-10).

mod common;
#[path = "support/done_scope.rs"]
mod done_scope_support;
#[path = "support/git.rs"]
mod git_support;

use common::{parse_json, read_text, run_todo, setup_proj};
use done_scope_support::{FORMAT_LINE, MARKER, NOW, Proj, done, project, repo_with_first_commit};
use git_support::{commit, git, write};
use serde_json::json;
use std::fs;
use std::process::Output;
use tempfile::TempDir;

// The `done` operations of `todo apply` get the same check, for the whole batch (T-174).

/// A TODO.md with T-001, which names `files` when given, and T-002, which names none.
fn two_tasks_body(files: Option<&str>) -> String {
    let mut text = format!(
        "{MARKER}\n{FORMAT_LINE}\n## Queue\n\n### T-001 · Scoped task\n- status: open\n- owner: —\n- priority: P1\n- difficulty: 1\n"
    );
    if let Some(files) = files {
        text.push_str(&format!("- files: {files}\n"));
    }
    text.push_str(
        "\n### T-002 · Other task\n- status: open\n- owner: —\n- priority: P1\n- difficulty: 1\n",
    );
    text
}

/// A project folder with the two tasks of [`two_tasks_body`].
fn two_tasks(files: Option<&str>) -> Proj {
    let tmp = TempDir::new().expect("tempdir");
    let (home, work, todo) = setup_proj(&tmp, &two_tasks_body(files));
    Proj {
        _tmp: tmp,
        home,
        work,
        todo,
    }
}

/// A note on T-002, which a batch applies along with the `done` of T-001.
const NOTE_OP: &str = r#"{"op":"note","task":"T-002","text":"checked"}"#;

/// The `done` operation of T-001, with its `commit` when given.
fn done_op(commit: Option<&str>) -> String {
    match commit {
        Some(c) => format!(r#"{{"op":"done","task":"T-001","commit":"{c}"}}"#),
        None => r#"{"op":"done","task":"T-001"}"#.to_string(),
    }
}

/// Writes `ops` as JSON lines to `ops.jsonl` in the project folder and runs
/// `todo --json --agent alice [extra] apply ops.jsonl` there.
fn apply(p: &Proj, ops: &[&str], extra: &[&str]) -> Output {
    write(&p.work, "ops.jsonl", &format!("{}\n", ops.join("\n")));
    let mut args = vec!["--json", "--agent", "alice"];
    args.extend_from_slice(extra);
    args.extend_from_slice(&["apply", "ops.jsonl"]);
    run_todo(&p.home, &p.work, &args, &[("TODO_TEST_NOW", NOW)]).expect("run todo")
}

#[test]
fn apply_done_inside_the_files_applies_the_whole_batch() {
    let p = two_tasks(Some("src/"));
    repo_with_first_commit(&p);
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    commit(&p.work, &["src/b.rs"], "T-001: work");

    let out = apply(&p, &[NOTE_OP, done_op(Some("HEAD")).as_str()], &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = read_text(&p.todo);
    assert!(text.contains("- status: done\n"), "{text}");
    assert!(
        text.contains("- note (2026-11-15, alice): checked\n"),
        "{text}"
    );
}

#[test]
fn apply_done_outside_the_files_refuses_the_batch_and_leaves_the_file_alone() {
    let p = two_tasks(Some("src/"));
    repo_with_first_commit(&p);
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    write(&p.work, "other.txt", "outside the task\n");
    commit(&p.work, &["src/b.rs", "other.txt"], "T-001: work");
    let before = fs::read(&p.todo).expect("read TODO.md");

    let out = apply(&p, &[NOTE_OP, done_op(Some("HEAD")).as_str()], &[]);
    assert_eq!(out.status.code(), Some(1));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "OUT_OF_SCOPE", "{json}");
    assert_eq!(
        json["error"]["files_outside"],
        json!(["other.txt"]),
        "{json}"
    );
    // The note before the `done` in the batch is not written either.
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}

#[test]
fn apply_done_outside_the_files_with_force_applies_and_notes_the_files() {
    let p = two_tasks(Some("src/"));
    repo_with_first_commit(&p);
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    write(&p.work, "other.txt", "outside the task\n");
    commit(&p.work, &["src/b.rs", "other.txt"], "T-001: work");

    let out = apply(&p, &[NOTE_OP, done_op(Some("HEAD")).as_str()], &["--force"]);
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
fn apply_done_of_a_lowest_level_task_with_files_needs_its_commit_in_git() {
    let p = two_tasks(Some("src/"));
    repo_with_first_commit(&p);
    let before = fs::read(&p.todo).expect("read TODO.md");

    let out = apply(&p, &[NOTE_OP, done_op(None).as_str()], &[]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(parse_json(&out.stdout)["error"]["code"], "MISSING_FIELD");
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}

#[test]
fn apply_done_without_git_needs_no_commit() {
    let p = two_tasks(Some("src/"));

    let out = apply(&p, &[NOTE_OP, done_op(None).as_str()], &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(read_text(&p.todo).contains("- status: done\n"));
}

#[test]
fn apply_done_with_an_unknown_commit_is_refused_as_done_refuses_it() {
    let p = two_tasks(Some("src/"));
    repo_with_first_commit(&p);
    let before = fs::read(&p.todo).expect("read TODO.md");

    let out = apply(&p, &[NOTE_OP, done_op(Some("deadbeef9999")).as_str()], &[]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(parse_json(&out.stdout)["error"]["code"], "BAD_VALUE");
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}

/// The `- commit:` line of a TODO.md text, or an empty string when there is none.
fn commit_line(text: &str) -> String {
    text.lines()
        .find(|line| line.starts_with("- commit: "))
        .unwrap_or_default()
        .to_string()
}

#[test]
fn apply_writes_the_commit_the_way_done_writes_it() {
    let p = two_tasks(Some("src/"));
    repo_with_first_commit(&p);
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    commit(&p.work, &["src/b.rs"], "T-001: work");
    let before = fs::read(&p.todo).expect("read TODO.md");
    let short = git(&p.work, &["rev-parse", "--short", "HEAD"]);

    // `done` writes the commit of HEAD as its short hash (R-WRITE-4).
    let done_out = run_todo(
        &p.home,
        &p.work,
        &[
            "--json", "--agent", "alice", "done", "T-001", "--commit", "HEAD",
        ],
        &[("TODO_TEST_NOW", NOW)],
    )
    .expect("run todo");
    assert!(
        done_out.status.success(),
        "{}",
        String::from_utf8_lossy(&done_out.stderr)
    );
    let by_done = commit_line(&read_text(&p.todo));
    assert_eq!(by_done, format!("- commit: {short}"));

    // `apply` of the same operation, from the same TODO.md, writes the same line.
    fs::write(&p.todo, &before).expect("restore TODO.md");
    let out = apply(&p, &[done_op(Some("HEAD")).as_str()], &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(commit_line(&read_text(&p.todo)), by_done);
}

#[test]
fn apply_keeps_a_full_hash_and_resolves_names_as_done_does() {
    let p = two_tasks(Some("src/"));
    repo_with_first_commit(&p);
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    commit(&p.work, &["src/b.rs"], "T-001: work");
    let full = git(&p.work, &["rev-parse", "HEAD"]);
    let work_short = git(&p.work, &["rev-parse", "--short", "HEAD"]);
    // A commit outside the task's files comes after the work, so HEAD~1 is the work commit, which
    // holds src/b.rs (R-SCOPE-3).
    write(&p.work, "notes.txt", "outside the task\n");
    commit(&p.work, &["notes.txt"], "T-002: notes");
    let before = fs::read(&p.todo).expect("read TODO.md");

    // A full hash is kept as it was given, as `done` keeps it.
    let out = apply(&p, &[done_op(Some(&full)).as_str()], &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        commit_line(&read_text(&p.todo)),
        format!("- commit: {full}")
    );

    // A name such as HEAD~1 is resolved to the short hash of its commit, the work commit here.
    fs::write(&p.todo, &before).expect("restore TODO.md");
    let out = apply(&p, &[done_op(Some("HEAD~1")).as_str()], &[]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        commit_line(&read_text(&p.todo)),
        format!("- commit: {work_short}")
    );
}

#[test]
fn apply_without_git_keeps_the_commit_as_given() {
    let p = two_tasks(Some("src/"));
    write(
        &p.work,
        "ops.jsonl",
        &format!("{}\n", done_op(Some("cafebabe"))),
    );

    let out = run_todo(
        &p.home,
        &p.work,
        &["--json", "--agent", "alice", "apply", "ops.jsonl"],
        &[("PATH", ""), ("TODO_TEST_NOW", NOW)],
    )
    .expect("run todo");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(commit_line(&read_text(&p.todo)), "- commit: cafebabe");
}

// The order of the checks of `done` and `apply` (T-158, T-173): the commit scope first, then the
// `verify` command, so a commit outside the task's files runs no command.

/// A `verify` command that writes `ran.txt` in the folder of TODO.md, so a test can see that it ran.
fn marker_check() -> String {
    if cfg!(windows) {
        "Set-Content -Path ran.txt -Value ok".to_string()
    } else {
        "echo ok > ran.txt".to_string()
    }
}

/// A TODO.md with T-001 at level 1, naming `files`, with the `verify` command `verify`.
fn verify_body(files: &str, verify: &str) -> String {
    format!(
        "{MARKER}\n{FORMAT_LINE}\n## Queue\n\n### T-001 · Scoped task\n- status: open\n- owner: —\n- priority: P1\n- difficulty: 1\n- files: {files}\n- verify: {verify}\n"
    )
}

/// A project with [`verify_body`] and a repository whose first commit is inside the files.
fn verified_repo_project() -> Proj {
    let tmp = TempDir::new().expect("tempdir");
    let (home, work, todo) = setup_proj(&tmp, &verify_body("src/", &marker_check()));
    let p = Proj {
        _tmp: tmp,
        home,
        work,
        todo,
    };
    repo_with_first_commit(&p);
    p
}

#[test]
fn done_refuses_a_commit_outside_the_files_before_the_verify_command_runs() {
    let p = verified_repo_project();
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    write(&p.work, "other.txt", "outside the task\n");
    commit(&p.work, &["src/b.rs", "other.txt"], "T-001: work");
    let before = fs::read(&p.todo).expect("read TODO.md");

    let out = done(&p, &["--commit", "HEAD"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(parse_json(&out.stdout)["error"]["code"], "OUT_OF_SCOPE");
    assert!(
        !p.work.join("ran.txt").exists(),
        "the verify command ran before the commit scope was checked"
    );
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}

#[test]
fn done_runs_the_verify_command_once_the_commit_is_inside_the_files() {
    let p = verified_repo_project();
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    commit(&p.work, &["src/b.rs"], "T-001: work");

    let out = done(&p, &["--commit", "HEAD"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(
        p.work.join("ran.txt").exists(),
        "the verify command did not run"
    );
    assert!(read_text(&p.todo).contains("verified: 2026-11-15"));
}

#[test]
fn apply_refuses_a_batch_with_a_commit_outside_the_files_before_the_verify_command_runs() {
    let p = verified_repo_project();
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    write(&p.work, "other.txt", "outside the task\n");
    commit(&p.work, &["src/b.rs", "other.txt"], "T-001: work");
    let before = fs::read(&p.todo).expect("read TODO.md");

    let out = apply(&p, &[done_op(Some("HEAD")).as_str()], &[]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(parse_json(&out.stdout)["error"]["code"], "OUT_OF_SCOPE");
    assert!(
        !p.work.join("ran.txt").exists(),
        "the verify command ran before the commit scope was checked"
    );
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}

// R-SCOPE-10: more than five files outside the task are counted by folder in the refusal and in the note.

/// Seven files outside `src/`: five in `crates/`, two next to TODO.md.
const SEVEN_OUTSIDE: [&str; 7] = [
    "crates/alpha/src/one.rs",
    "crates/alpha/src/two.rs",
    "crates/beta/three.rs",
    "crates/beta/four.rs",
    "crates/gamma/five.rs",
    "notes-one.md",
    "notes-two.md",
];

/// Commits [`SEVEN_OUTSIDE`] as the work of T-001, next to the first commit inside `src/`.
fn commit_seven_files_outside(p: &Proj) {
    for rel in SEVEN_OUTSIDE {
        write(&p.work, rel, "outside the task\n");
    }
    commit(&p.work, &SEVEN_OUTSIDE, "T-001: work");
}

#[test]
fn many_files_outside_are_counted_by_folder() {
    let p = project("1", Some("src/"));
    repo_with_first_commit(&p);
    commit_seven_files_outside(&p);
    let before = fs::read(&p.todo).expect("read TODO.md");

    let out = done(&p, &["--commit", "HEAD"]);
    assert_eq!(out.status.code(), Some(1));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "OUT_OF_SCOPE", "{json}");
    let message = json["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains("7 files in "), "{json}");
    assert!(message.contains("(crates/ 5, ./ 2)"), "{json}");
    assert!(message.contains("--add-files"), "{json}");
    let outside = json["error"]["files_outside"].as_array();
    assert_eq!(outside.map(Vec::len), Some(7), "{json}");
    for rel in SEVEN_OUTSIDE {
        assert!(
            outside.is_some_and(|list| list.contains(&json!(rel))),
            "{rel} is missing from files_outside: {json}"
        );
    }
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}

#[test]
fn the_forced_note_counts_many_files() {
    let p = project("1", Some("src/"));
    repo_with_first_commit(&p);
    commit_seven_files_outside(&p);
    let short = git(&p.work, &["rev-parse", "--short", "HEAD"]);

    let out = done(&p, &["--commit", "HEAD", "--force"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = read_text(&p.todo);
    assert!(text.contains(&format!("- commit: {short}\n")), "{text}");
    assert!(
        text.contains(&format!(
            "- note (2026-11-15, alice): forced done outside files: 7 files in {short} (crates/ 5, ./ 2)\n"
        )),
        "{text}"
    );
}
