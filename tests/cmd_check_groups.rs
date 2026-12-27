//! Tests for the grouped warnings of `check` (R-CHECK-3): more than 5 warnings of one kind become one
//! line with the count, the first three IDs and the command that lists them all; `--all` prints each
//! of them; the other warnings come first, and `--json` carries the same lines. Every fixture here is
//! invented (TEST-4).

mod common;

use common::{parse_json, run_todo, setup_fixture_proj, setup_proj, stderr_text, stdout_text};
use std::fs;
use tempfile::TempDir;

/// The header every fixture here starts with (AGENTS.md "Test rules"), then the `## Tasks` section.
const HEADER: &str = "<!-- TEST FIXTURE: invented data, not a real task list -->\n\
<!-- todo-format: 3 -->\n\
## Tasks\n\n";

/// The one line `check` prints for six done tasks whose verify command has not passed, without the
/// `warning: ` prefix of standard error.
const GROUPED_VERIFY: &str = "TODO.md: 6 done tasks whose verify command has not passed: T-001, T-002, T-003, \u{2026} (todo verify --wave runs them; todo check --all lists them)";

/// `n` done tasks, `T-001` to `T-00n`, at level 2. Each has `- verify: exit 0` and no `verified`
/// line, so `check` warns that its verify command has not passed (R-VERIFY-2).
fn done_tasks(n: usize) -> String {
    let tasks = (1..=n)
        .map(|i| {
            format!(
                "### T-{i:03} · Finished task {i}\n\
- status: done\n\
- owner: alice\n\
- priority: P1 · difficulty: 2\n\
- verify: exit 0\n\n"
            )
        })
        .collect::<Vec<_>>()
        .concat();
    format!("{HEADER}{tasks}")
}

/// `n` open tasks, `T-001` to `T-00n`, at level 2, none of them with a `summary`.
fn open_tasks_without_summary(n: usize) -> String {
    let tasks = (1..=n)
        .map(|i| {
            format!(
                "### T-{i:03} · Open task {i}\n\
- status: open\n\
- owner: —\n\
- priority: P1 · difficulty: 2\n\
- why: the list needs this step\n\
- accept: the step is done\n\n"
            )
        })
        .collect::<Vec<_>>()
        .concat();
    format!("{HEADER}{tasks}")
}

/// The lines of `stderr` that contain `needle`.
fn lines_with<'a>(stderr: &'a str, needle: &str) -> Vec<&'a str> {
    stderr
        .lines()
        .filter(|line| line.contains(needle))
        .collect()
}

#[test]
fn more_than_five_become_one_line() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, &done_tasks(6));

    let out = run_todo(&home, &work, &["check"], &[]).unwrap();
    // A warning does not change the exit code: the file is otherwise clean, so `check` exits 0.
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    let stderr = stderr_text(&out);
    let verify_lines = lines_with(&stderr, "has not passed");
    assert_eq!(verify_lines.len(), 1, "{stderr}");
    assert_eq!(
        verify_lines[0],
        format!("warning: {GROUPED_VERIFY}"),
        "{stderr}"
    );
    assert!(!stderr.contains("T-004"), "{stderr}");
}

#[test]
fn five_are_printed_one_by_one() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, &done_tasks(5));

    let out = run_todo(&home, &work, &["check"], &[]).unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    let stderr = stderr_text(&out);
    assert_eq!(lines_with(&stderr, "has not passed").len(), 5, "{stderr}");
    assert!(
        stderr.contains("T-005: done, but its verify command has not passed (todo verify --wave)"),
        "{stderr}"
    );
    assert!(!stderr.contains('\u{2026}'), "{stderr}");
    assert!(!stderr.contains("todo check --all lists them"), "{stderr}");
}

#[test]
fn all_prints_every_warning() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, &done_tasks(6));

    let out = run_todo(&home, &work, &["check", "--all"], &[]).unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    let stderr = stderr_text(&out);
    assert_eq!(lines_with(&stderr, "has not passed").len(), 6, "{stderr}");
    assert!(
        lines_with(&stderr, "todo check --all lists them").is_empty(),
        "{stderr}"
    );
}

#[test]
fn the_other_warnings_come_first() {
    // One open task names an absolute path in `files`: a warning of its own, printed before the
    // grouped warnings of the done tasks (R-SCOPE-1, R-CHECK-3).
    let body = format!(
        "{}### T-007 · Names an absolute path\n\
- status: open\n\
- owner: —\n\
- priority: P1 · difficulty: 2\n\
- summary: A plain sentence for people.\n\
- files: C:/abs/a.rs\n",
        done_tasks(6)
    );
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, &body);

    let out = run_todo(&home, &work, &["check"], &[]).unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    let stderr = stderr_text(&out);
    let absolute = stderr
        .find("is absolute")
        .unwrap_or_else(|| panic!("{stderr}"));
    let grouped = stderr
        .find("6 done tasks whose verify command has not passed:")
        .unwrap_or_else(|| panic!("{stderr}"));
    assert!(absolute < grouped, "{stderr}");
}

#[test]
fn json_has_the_same_lines() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, &done_tasks(6));

    let out = run_todo(&home, &work, &["--json", "check"], &[]).unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(
        json["warnings"],
        serde_json::json!([GROUPED_VERIFY]),
        "{json}"
    );
}

#[test]
fn entries_without_a_summary_are_grouped() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, &open_tasks_without_summary(6));

    let out = run_todo(&home, &work, &["check"], &[]).unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    let stderr = stderr_text(&out);
    let grouped = "TODO.md: 6 unfinished tasks or milestones without a summary: T-001, T-002, T-003, \u{2026} (write each with todo set <ID> --summary; todo check --all lists them)";
    assert_eq!(
        lines_with(&stderr, "without a summary"),
        vec![format!("warning: {grouped}")],
        "{stderr}"
    );
    assert!(lines_with(&stderr, "no summary").is_empty(), "{stderr}");
}

// `todo check` reports a blocked task that has no block-reason note, at the task's line (T-142;
// R-CHECK-1). The reason is the one `Task::blocked_reason` reads, as `summary` and the report show
// it. The fixture is invented.

/// The 1-based line of the heading of task `id` in `text`.
fn heading_line(text: &str, id: &str) -> usize {
    let prefix = format!("### {id} ");
    text.lines()
        .position(|line| line.starts_with(&prefix))
        .unwrap_or_else(|| panic!("no heading for {id}"))
        + 1
}

#[test]
fn check_reports_blocked_tasks_without_a_block_reason_note_at_their_line() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _todo) = setup_fixture_proj(&tmp, "check_blocked_reason.md");
    let text = fs::read_to_string(work.join("TODO.md")).unwrap();

    let out = run_todo(&home, &work, &["check"], &[]).unwrap();
    // A problem, like the other task state problems: `check` exits 1 when it finds any.
    assert_eq!(out.status.code(), Some(1), "{}", stdout_text(&out));
    let stdout = stdout_text(&out);

    let reported: Vec<&str> = stdout
        .lines()
        .filter(|line| line.contains("blocked task has no reason note"))
        .collect();
    let expected: Vec<String> = ["T-002", "T-003", "T-004", "T-005"]
        .iter()
        .map(|id| {
            format!(
                "TODO.md:{}: {id}: blocked task has no reason note",
                heading_line(&text, id)
            )
        })
        .collect();
    let expected: Vec<&str> = expected.iter().map(String::as_str).collect();
    assert_eq!(reported, expected, "{stdout}");
}

#[test]
fn a_blocked_task_with_a_reason_is_not_reported() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _todo) = setup_fixture_proj(&tmp, "check_blocked_reason.md");
    let out = run_todo(&home, &work, &["check"], &[]).unwrap();
    let stdout = stdout_text(&out);
    for id in ["T-001", "T-006"] {
        assert!(
            !stdout.contains(&format!("{id}: blocked task has no reason note")),
            "{stdout}"
        );
    }
}
