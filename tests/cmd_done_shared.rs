//! CLI tests for `done` with several task IDs that share one commit (R-SCOPE-9, GitHub issue 19).
//! All of the tasks finish or none does, the files of the commit are compared with the `files` of all
//! of them together, and a `verify` command that they share runs once. Every fixture is invented
//! (TEST-4 and the fixture marker of AGENTS.md "Test rules"), and each test runs in a temporary folder.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use serde_json::json;
use tempfile::TempDir;

use common::{parse_json, read_text, run_todo, setup_proj, stderr_text};

const MARKER: &str = "<!-- TEST FIXTURE: invented data, not a real task list -->";

/// The clock of the notes that `done` writes.
const NOW: &str = "2026-11-15T14:30:00+01:00";

/// The format line of the fixtures: format 3, the current one (`docs/format.md` §18).
const FORMAT_LINE: &str = "<!-- todo-format: 3 -->";

/// The three tasks of the fixture, each at level 1 with the one file it names.
const TASKS: [(&str, &str); 3] = [
    ("T-001", "src/a.rs"),
    ("T-002", "src/b.rs"),
    ("T-003", "src/c.rs"),
];

/// The owners of [`TASKS`] when all of them are alice's.
const ALICE: [&str; 3] = ["alice", "alice", "alice"];

/// No `verify` line on any of [`TASKS`].
const NO_VERIFY: [Option<&str>; 3] = [None, None, None];

/// A TODO.md with the milestone T-010 above the tasks of [`TASKS`]. Each task is claimed by its owner
/// in `owners`, at level 1 and under T-010, and has the `verify` line given in `verify`, when any.
fn queue(owners: [&str; 3], verify: [Option<&str>; 3]) -> String {
    let mut text = format!("{MARKER}\n{FORMAT_LINE}\n## Queue\n\n");
    text.push_str(
        "### T-010 · Shared commit\n- status: open\n- owner: —\n- priority: P1 · type: milestone\n\
         - goal: three tasks that share one commit finish together\n- note (2026-11-15, planner): added\n",
    );
    for (i, &(id, file)) in TASKS.iter().enumerate() {
        let owner = owners[i];
        text.push_str(&format!(
            "\n### {id} · Part of the shared commit\n- status: claimed\n- owner: {owner}\n- claimed: 2026-11-15T14:00+01:00\n- priority: P1 · difficulty: 1\n- milestone: T-010\n- files: {file}\n"
        ));
        if let Some(line) = verify[i] {
            text.push_str(&format!("- verify: {line}\n"));
        }
        text.push_str("- note (2026-11-15, planner): added\n");
    }
    text
}

struct Proj {
    _tmp: TempDir,
    home: PathBuf,
    work: PathBuf,
    todo: PathBuf,
}

/// A project folder whose TODO.md is [`queue`] with `owners` and `verify`. No git yet.
fn project(owners: [&str; 3], verify: [Option<&str>; 3]) -> Proj {
    let tmp = TempDir::new().expect("tempdir");
    let (home, work, todo) = setup_proj(&tmp, &queue(owners, verify));
    Proj {
        _tmp: tmp,
        home,
        work,
        todo,
    }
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

/// Makes the project folder a repository whose first commit holds TODO.md and nothing else.
fn repo(p: &Proj) {
    git(&p.work, &["init", "-q"]);
    commit(&p.work, &["TODO.md"], "start");
}

/// Writes each of `paths` with a line of text and commits them together, with `subject` as message.
fn work_commit(p: &Proj, paths: &[&str], subject: &str) {
    for path in paths {
        write(&p.work, path, "invented\n");
    }
    commit(&p.work, paths, subject);
}

/// `todo --json done <ids> --agent alice` plus `extra`, run in the project folder at the test clock.
fn done(p: &Proj, ids: &[&str], extra: &[&str]) -> Output {
    let mut args = vec!["--json", "done"];
    args.extend_from_slice(ids);
    args.extend_from_slice(&["--agent", "alice"]);
    args.extend_from_slice(extra);
    run_todo(&p.home, &p.work, &args, &[("TODO_TEST_NOW", NOW)]).expect("run todo")
}

/// The text of task `id` in `text`: from its heading to the next heading, or to the end. Empty when
/// `text` has no such heading, so the assertion that looks for a line in it fails.
fn block_of<'a>(text: &'a str, id: &str) -> &'a str {
    let Some(start) = text.find(format!("### {id} · ").as_str()) else {
        return "";
    };
    let rest = &text[start + 1..];
    let end = rest
        .find("\n### ")
        .map_or(text.len(), |i| start + 1 + i + 1);
    &text[start..end]
}

/// A `verify` command that appends one line to `runs` and passes, on the platform's default shell, as
/// tests/cmd_verify_groups.rs does. The path is absolute and quoted.
fn counting_check(runs: &Path) -> String {
    if cfg!(windows) {
        format!("Add-Content -Path '{}' -Value x; exit 0", runs.display())
    } else {
        format!("echo x >> '{}'; exit 0", runs.display())
    }
}

/// The file that [`counting_check`] appends to: in the temporary folder, outside the repository.
fn runs_file(p: &Proj) -> PathBuf {
    p._tmp.path().join("runs.txt")
}

#[test]
fn one_commit_finishes_all_the_tasks() {
    let p = project(ALICE, NO_VERIFY);
    repo(&p);
    work_commit(
        &p,
        &["src/a.rs", "src/b.rs", "src/c.rs"],
        "T-001, T-002, T-003: work",
    );
    let short = git(&p.work, &["rev-parse", "--short", "HEAD"]);

    let out = done(
        &p,
        &["T-001", "T-002", "T-003"],
        &["--commit", "HEAD", "--note", "all in one"],
    );
    assert!(out.status.success(), "{}", stderr_text(&out));
    let text = read_text(&p.todo);
    for (id, file) in TASKS {
        let block = block_of(&text, id);
        assert!(block.contains("- status: done\n"), "{text}");
        assert!(block.contains(&format!("- commit: {short}\n")), "{text}");
        assert!(block.contains(&format!("- files: {file}\n")), "{text}");
    }
    assert!(
        block_of(&text, "T-001").contains(
            "- note (2026-11-15, alice): done — all in one (commit shared with T-002, T-003)\n"
        ),
        "{text}"
    );
}

#[test]
fn without_a_note_the_note_names_the_others() {
    let p = project(ALICE, NO_VERIFY);
    repo(&p);
    work_commit(
        &p,
        &["src/a.rs", "src/b.rs", "src/c.rs"],
        "T-001, T-002, T-003: work",
    );

    let out = done(&p, &["T-001", "T-002", "T-003"], &["--commit", "HEAD"]);
    assert!(out.status.success(), "{}", stderr_text(&out));
    let text = read_text(&p.todo);
    assert!(
        block_of(&text, "T-001")
            .contains("- note (2026-11-15, alice): done — commit shared with T-002, T-003\n"),
        "{text}"
    );
    assert!(
        block_of(&text, "T-002")
            .contains("- note (2026-11-15, alice): done — commit shared with T-001, T-003\n"),
        "{text}"
    );
}

#[test]
fn a_file_of_none_of_them_refuses_all() {
    let p = project(ALICE, NO_VERIFY);
    repo(&p);
    work_commit(
        &p,
        &["src/a.rs", "src/b.rs", "src/c.rs", "other.txt"],
        "T-001, T-002, T-003: work",
    );
    let before = fs::read(&p.todo).expect("read TODO.md");

    let out = done(&p, &["T-001", "T-002", "T-003"], &["--commit", "HEAD"]);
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
fn force_finishes_all_and_notes_the_file() {
    let p = project(ALICE, NO_VERIFY);
    repo(&p);
    work_commit(
        &p,
        &["src/a.rs", "src/b.rs", "src/c.rs", "other.txt"],
        "T-001, T-002, T-003: work",
    );

    let out = done(
        &p,
        &["T-001", "T-002", "T-003"],
        &["--commit", "HEAD", "--force"],
    );
    assert!(out.status.success(), "{}", stderr_text(&out));
    let text = read_text(&p.todo);
    for (id, _) in TASKS {
        let block = block_of(&text, id);
        assert!(block.contains("- status: done\n"), "{text}");
        assert!(
            block.contains("- note (2026-11-15, alice): forced done outside files: other.txt\n"),
            "{text}"
        );
    }
}

#[test]
fn a_task_of_another_agent_refuses_all() {
    let p = project(["alice", "bob", "alice"], NO_VERIFY);
    repo(&p);
    work_commit(
        &p,
        &["src/a.rs", "src/b.rs", "src/c.rs"],
        "T-001, T-002, T-003: work",
    );
    let before = fs::read(&p.todo).expect("read TODO.md");

    // T-002 is claimed by bob, so T-001 and T-003 are not finished either.
    let out = done(&p, &["T-001", "T-002", "T-003"], &["--commit", "HEAD"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}

#[test]
fn the_same_check_runs_once() {
    let p = project(ALICE, NO_VERIFY);
    // T-001 and T-002 name the same command; the file it appends to lies outside the repository.
    let check = counting_check(&runs_file(&p));
    fs::write(
        &p.todo,
        queue(ALICE, [Some(check.as_str()), Some(check.as_str()), None]),
    )
    .expect("rewrite TODO.md");
    repo(&p);
    work_commit(&p, &["src/a.rs", "src/b.rs"], "T-001, T-002: work");

    let out = done(&p, &["T-001", "T-002"], &["--commit", "HEAD"]);
    assert!(out.status.success(), "{}", stderr_text(&out));
    assert_eq!(
        read_text(&runs_file(&p)).lines().count(),
        1,
        "the shared check runs once"
    );
    let text = read_text(&p.todo);
    for id in ["T-001", "T-002"] {
        assert!(
            block_of(&text, id).contains("- verified: 2026-11-15"),
            "{text}"
        );
    }
}

#[test]
fn a_failed_check_writes_nothing() {
    let p = project(ALICE, [Some("exit 0"), Some("exit 1"), None]);
    repo(&p);
    work_commit(&p, &["src/a.rs", "src/b.rs"], "T-001, T-002: work");
    let before = fs::read(&p.todo).expect("read TODO.md");

    // T-001 passes and T-002 fails: neither is finished, and TODO.md keeps its bytes.
    let out = done(&p, &["T-001", "T-002"], &["--commit", "HEAD"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(parse_json(&out.stdout)["error"]["code"], "VERIFY_FAILED");
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}

#[test]
fn usage_and_kinds() {
    let p = project(ALICE, NO_VERIFY);
    repo(&p);
    work_commit(&p, &["src/a.rs", "src/b.rs"], "T-001, T-002: work");
    let before = fs::read(&p.todo).expect("read TODO.md");

    // Several tasks need --commit: without it the command is a usage error.
    let out = done(&p, &["T-001", "T-002"], &[]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);

    // A task named twice is a usage error too.
    let out = done(&p, &["T-001", "T-001"], &["--commit", "HEAD"]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);

    // Something that is not a task ID is a usage error.
    let out = done(&p, &["T-001", "t1"], &["--commit", "HEAD"]);
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);

    // A milestone is an entry that is not a task: refused, and nothing is written.
    let out = done(&p, &["T-001", "T-010"], &["--commit", "HEAD"]);
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(parse_json(&out.stdout)["error"]["code"], "BAD_VALUE");
    assert_eq!(fs::read(&p.todo).expect("read TODO.md"), before);
}

#[test]
fn json_has_the_tasks_and_the_milestone() {
    let p = project(ALICE, NO_VERIFY);
    repo(&p);
    work_commit(
        &p,
        &["src/a.rs", "src/b.rs", "src/c.rs"],
        "T-001, T-002, T-003: work",
    );

    let out = done(&p, &["T-001", "T-002", "T-003"], &["--commit", "HEAD"]);
    assert!(out.status.success(), "{}", stderr_text(&out));
    let json = parse_json(&out.stdout);
    let tasks = json["data"]["tasks"].as_array().expect("data.tasks");
    let ids: Vec<&str> = tasks
        .iter()
        .map(|t| t["id"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(ids, ["T-001", "T-002", "T-003"], "{json}");
    for task in tasks {
        assert!(task.get("check").is_some(), "{json}");
    }
    // The milestone is ready to close once all its tasks are done; done does not close it.
    assert_eq!(json["data"]["ready_to_close"][0]["id"], "T-010", "{json}");

    // A single task keeps the `id` of its JSON data.
    let single = project(ALICE, NO_VERIFY);
    repo(&single);
    work_commit(&single, &["src/a.rs"], "T-001: work");
    let out = done(&single, &["T-001"], &["--commit", "HEAD"]);
    assert!(out.status.success(), "{}", stderr_text(&out));
    assert_eq!(parse_json(&out.stdout)["data"]["id"], "T-001");
}
