//! CLI tests that done --commit HEAD refuses the commit of another task (R-SCOPE-7). Every fixture is invented (TEST-4).

mod common;
#[path = "support/git.rs"]
mod git_support;

use std::fs;
use std::path::PathBuf;
use std::process::Output;

use tempfile::TempDir;

use common::{parse_json, read_text, run_todo, setup_proj};
use git_support::{commit, first_commit, git, write};

const MARKER: &str = "<!-- TEST FIXTURE: invented data, not a real task list -->";

/// The clock of the notes that `done` writes.
const NOW: &str = "2026-11-15T14:30:00+01:00";

/// The format line of the fixtures: format 3, the current one (`docs/format.md` §18).
const FORMAT_LINE: &str = "<!-- todo-format: 3 -->";

/// The TODO.md of the tests: the open tasks T-001 and T-002 at level 2 without files, and the
/// milestone T-010 with a goal and no task below it.
fn body() -> String {
    format!(
        "{MARKER}\n{FORMAT_LINE}\n## Queue\n\n\
         ### T-001 · First task\n- status: open\n- owner: —\n- priority: P1\n- difficulty: 2\n\n\
         ### T-002 · Second task\n- status: open\n- owner: —\n- priority: P1\n- difficulty: 2\n\n\
         ### T-010 · Shared checkouts\n- status: open\n- owner: —\n- priority: P1 · type: milestone\n\
         - goal: workers in one folder record their own commits\n"
    )
}

struct Proj {
    _tmp: TempDir,
    home: PathBuf,
    work: PathBuf,
    todo: PathBuf,
}

/// A project folder with the TODO.md of [`body`]. No git yet.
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

/// Makes the project folder a repository whose first commit, `Start`, holds TODO.md.
fn repo_with_start(p: &Proj) {
    first_commit(&p.work, &["TODO.md"], "Start");
}

/// A project whose commits are `Start`, `T-001: first work` (src/a.rs) and, as HEAD,
/// `head_subject` (src/b.rs).
fn project_with_head(head_subject: &str) -> Proj {
    let p = project();
    repo_with_start(&p);
    write(&p.work, "src/a.rs", "pub fn a() {}\n");
    commit(&p.work, &["src/a.rs"], "T-001: first work");
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    commit(&p.work, &["src/b.rs"], head_subject);
    p
}

/// `todo --json done <task> --agent alice` plus `extra`, run in the project folder.
fn done(p: &Proj, task: &str, extra: &[&str]) -> Output {
    let mut args = vec!["--json", "done", task, "--agent", "alice"];
    args.extend_from_slice(extra);
    run_todo(&p.home, &p.work, &args, &[("TODO_TEST_NOW", NOW)]).expect("run todo")
}

#[test]
fn another_tasks_commit_at_head_is_refused_and_the_own_one_is_named() {
    let p = project_with_head("T-002: second work");
    let own = git(&p.work, &["rev-parse", "--short", "HEAD~1"]);
    let head = git(&p.work, &["rev-parse", "--short", "HEAD"]);
    let before = fs::read(&p.todo).expect("read TODO.md");

    let out = done(&p, "T-001", &["--commit", "HEAD"]);
    assert_eq!(out.status.code(), Some(1));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "BAD_VALUE", "{json}");
    let message = json["error"]["message"].as_str().unwrap_or_default();
    assert!(message.contains("T-002: second work"), "{json}");
    assert!(message.contains("T-001: first work"), "{json}");
    assert!(message.contains(&format!("pass --commit {own}")), "{json}");
    assert_eq!(
        json["error"]["own_commit"].as_str(),
        Some(own.as_str()),
        "{json}"
    );
    assert_eq!(
        json["error"]["head_commit"].as_str(),
        Some(head.as_str()),
        "{json}"
    );
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}

#[test]
fn the_named_commit_finishes_the_task() {
    let p = project_with_head("T-002: second work");
    let own = git(&p.work, &["rev-parse", "--short", "HEAD~1"]);

    let out = done(&p, "T-001", &["--commit", own.as_str()]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = read_text(&p.todo);
    assert!(text.contains(&format!("- commit: {own}\n")), "{text}");

    // In a second project in the same state, the hash of HEAD is passed: a commit named by its
    // hash is not refused, even when it belongs to another task.
    let second = project_with_head("T-002: second work");
    let head = git(&second.work, &["rev-parse", "--short", "HEAD"]);
    let out = done(&second, "T-001", &["--commit", head.as_str()]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = read_text(&second.todo);
    assert!(text.contains(&format!("- commit: {head}\n")), "{text}");
}

#[test]
fn force_takes_head_as_it_is() {
    let p = project_with_head("T-002: second work");
    let head = git(&p.work, &["rev-parse", "--short", "HEAD"]);

    let out = done(&p, "T-001", &["--commit", "HEAD", "--force"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = read_text(&p.todo);
    assert!(text.contains(&format!("- commit: {head}\n")), "{text}");
}

#[test]
fn head_is_taken_when_it_names_the_task_or_no_task() {
    for head_subject in [
        "T-001: more work",
        "T-001, T-002: shared work",
        "Release 1.0.0: notes",
    ] {
        let p = project_with_head(head_subject);
        let head = git(&p.work, &["rev-parse", "--short", "HEAD"]);

        let out = done(&p, "T-001", &["--commit", "HEAD"]);
        assert!(
            out.status.success(),
            "{head_subject}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let text = read_text(&p.todo);
        assert!(text.contains(&format!("- commit: {head}\n")), "{text}");
    }
}

#[test]
fn a_task_without_a_commit_of_its_own_takes_head() {
    let p = project();
    repo_with_start(&p);
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    commit(&p.work, &["src/b.rs"], "T-002: second work");
    let head = git(&p.work, &["rev-parse", "--short", "HEAD"]);

    let out = done(&p, "T-001", &["--commit", "HEAD"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = read_text(&p.todo);
    assert!(text.contains(&format!("- commit: {head}\n")), "{text}");
}

#[test]
fn a_milestone_takes_head() {
    let p = project();
    repo_with_start(&p);
    write(&p.work, "src/a.rs", "pub fn a() {}\n");
    commit(&p.work, &["src/a.rs"], "T-010: first part");
    write(&p.work, "src/b.rs", "pub fn b() {}\n");
    commit(&p.work, &["src/b.rs"], "T-002: second work");

    let out = done(&p, "T-010", &["--commit", "HEAD"]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = read_text(&p.todo);
    assert!(text.contains("- status: done\n"), "{text}");
}
