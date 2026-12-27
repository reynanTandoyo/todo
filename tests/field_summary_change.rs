//! CLI tests for writing the `summary` field of a task with `apply`, `set` and `split` (R-WRITE-19).

mod common;
#[path = "support/field_summary.rs"]
mod field_summary_support;

use common::{parse_json, read_todo, setup_proj, stderr_text};
use field_summary_support::{BASE, run_at_now, run_stdin, stamped, with_note_dates_masked};
use std::fs;
use tempfile::TempDir;

/// `BASE` with `summary` written on its own line, directly after `why`.
fn base_with_summary(summary: &str) -> String {
    BASE.replace("- problem:", &format!("- summary: {summary}\n- problem:"))
}

#[test]
fn apply_add_and_set_write_summary_in_the_field_order() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, BASE);

    let applied = run_stdin(
        &home,
        &work,
        &["--json", "--agent", "alice", "apply", "-"],
        "{\"op\":\"add\",\"ref\":\"buffer\",\"title\":\"Frame buffer\",\"priority\":\"P1\",\"difficulty\":\"3\",\"why\":\"the buffer holds the frame\",\"summary\":\"The memory that holds one frame.\"}\n\
{\"op\":\"set\",\"task\":\"T-001\",\"summary\":\"The first picture the renderer draws.\"}\n",
    );
    assert_eq!(
        applied.status.code(),
        Some(0),
        "stderr: {}",
        stderr_text(&applied)
    );

    let expected = stamped(
        &(base_with_summary("The first picture the renderer draws.")
            + "\n### T-002 · Frame buffer\n\
- status: open\n\
- owner: —\n\
- priority: P1 · difficulty: 3\n\
- why: the buffer holds the frame\n\
- summary: The memory that holds one frame.\n\
- note (2026-11-18, alice): added\n"),
    );
    assert_eq!(
        with_note_dates_masked(&read_todo(&work)),
        with_note_dates_masked(&expected)
    );
}

#[test]
fn apply_add_reads_summary_from_fields_and_turns_line_breaks_into_spaces() {
    // `summary` given inside `fields` must be written as the field, not dropped as a known key.
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, BASE);

    let applied = run_stdin(
        &home,
        &work,
        &["--json", "--agent", "alice", "apply", "-"],
        "{\"op\":\"add\",\"title\":\"Reason in fields\",\"priority\":\"P2\",\"difficulty\":\"3\",\"fields\":{\"summary\":\"carried in fields\"}}\n\
{\"op\":\"add\",\"title\":\"Two lines\",\"priority\":\"P2\",\"difficulty\":\"3\",\"summary\":\"First line\\nsecond line\"}\n",
    );
    assert_eq!(
        applied.status.code(),
        Some(0),
        "stderr: {}",
        stderr_text(&applied)
    );

    let first = run_at_now(&home, &work, &["--json", "show", "T-002"]);
    assert_eq!(
        parse_json(&first.stdout)["data"]["summary"],
        "carried in fields"
    );
    let second = run_at_now(&home, &work, &["--json", "show", "T-003"]);
    assert_eq!(
        parse_json(&second.stdout)["data"]["summary"],
        "First line second line"
    );
    let text = read_todo(&work);
    assert_eq!(
        text.matches("- summary: carried in fields\n").count(),
        1,
        "{text}"
    );
    assert!(
        text.contains("- summary: First line second line\n"),
        "{text}"
    );
}

#[test]
fn a_refused_apply_with_a_summary_leaves_the_file_alone() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, BASE);
    let before = fs::read(&todo_file).unwrap();

    // The second operation names a task that does not exist: nothing of the batch is written.
    let applied = run_stdin(
        &home,
        &work,
        &["--json", "--agent", "alice", "apply", "-"],
        "{\"op\":\"add\",\"title\":\"Never written\",\"priority\":\"P2\",\"difficulty\":\"3\",\"summary\":\"Not written.\"}\n\
{\"op\":\"set\",\"task\":\"T-999\",\"summary\":\"No such task.\"}\n",
    );
    assert!(
        !applied.status.success(),
        "stderr: {}",
        stderr_text(&applied)
    );
    assert_eq!(fs::read(&todo_file).unwrap(), before);
}

#[test]
fn set_summary_inserts_after_why_replaces_in_place_and_unsets() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, BASE);

    // No `summary` yet: the line goes directly after `why`, before `problem`.
    let set = run_at_now(
        &home,
        &work,
        &[
            "--json",
            "--agent",
            "alice",
            "set",
            "T-001",
            "--summary",
            "The first picture the renderer draws.",
        ],
    );
    assert_eq!(set.status.code(), Some(0), "stderr: {}", stderr_text(&set));
    assert_eq!(
        parse_json(&set.stdout)["data"]["summary"],
        "The first picture the renderer draws."
    );
    assert_eq!(
        read_todo(&work),
        stamped(&base_with_summary("The first picture the renderer draws."))
    );

    // A second `set` replaces the line where it stands: still one summary line.
    let again = run_at_now(
        &home,
        &work,
        &[
            "--agent",
            "alice",
            "set",
            "T-001",
            "--summary",
            "The first frame, drawn.",
        ],
    );
    assert_eq!(
        again.status.code(),
        Some(0),
        "stderr: {}",
        stderr_text(&again)
    );
    assert_eq!(
        read_todo(&work),
        stamped(&base_with_summary("The first frame, drawn."))
    );

    // `--unset summary` removes only that line: the file is the original again.
    let unset = run_at_now(
        &home,
        &work,
        &["--agent", "alice", "set", "T-001", "--unset", "summary"],
    );
    assert_eq!(
        unset.status.code(),
        Some(0),
        "stderr: {}",
        stderr_text(&unset)
    );
    assert_eq!(read_todo(&work), stamped(BASE));
}

#[test]
fn set_field_summary_is_the_same_field_as_the_summary_flag() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, BASE);

    let set = run_at_now(
        &home,
        &work,
        &[
            "--agent",
            "alice",
            "set",
            "T-001",
            "--field",
            "summary=Written through the field flag.",
        ],
    );
    assert_eq!(set.status.code(), Some(0), "stderr: {}", stderr_text(&set));
    let text = read_todo(&work);
    assert_eq!(text.matches("- summary: ").count(), 1, "{text}");
    assert_eq!(
        text,
        stamped(&base_with_summary("Written through the field flag."))
    );
}

#[test]
fn set_summary_reads_stdin_and_an_at_file_and_line_breaks_become_spaces() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, BASE);

    // `set --summary -` reads standard input; the line break becomes a space.
    let from_stdin = run_stdin(
        &home,
        &work,
        &[
            "--json",
            "--agent",
            "alice",
            "set",
            "T-001",
            "--summary",
            "-",
        ],
        "First line\nsecond line\n",
    );
    assert_eq!(
        from_stdin.status.code(),
        Some(0),
        "stderr: {}",
        stderr_text(&from_stdin)
    );
    assert_eq!(
        parse_json(&from_stdin.stdout)["data"]["summary"],
        "First line second line"
    );

    // `set --summary @path` reads a UTF-8 file with a byte-order mark from a folder with spaces and `é`.
    let sub = work.join("my notes café");
    fs::create_dir_all(&sub).unwrap();
    let msg_file = sub.join("summary.txt");
    fs::write(&msg_file, "\u{feff}Replaced from a file\n").unwrap();
    let at_arg = format!("@{}", msg_file.display());
    let from_file = run_at_now(
        &home,
        &work,
        &[
            "--json",
            "--agent",
            "alice",
            "set",
            "T-001",
            "--summary",
            &at_arg,
        ],
    );
    assert_eq!(
        from_file.status.code(),
        Some(0),
        "stderr: {}",
        stderr_text(&from_file)
    );
    assert_eq!(
        parse_json(&from_file.stdout)["data"]["summary"],
        "Replaced from a file"
    );
    assert_eq!(
        read_todo(&work).matches("- summary: ").count(),
        1,
        "one summary line after two sets"
    );
}

#[test]
fn set_summary_is_refused_for_a_task_another_agent_holds_and_leaves_the_file_alone() {
    let tmp = TempDir::new().unwrap();
    let claimed = BASE
        .replace(
            "- owner: —\n",
            "- owner: bob\n- claimed: 2026-11-18T09:00+01:00\n",
        )
        .replace("- status: open\n", "- status: claimed\n");
    let (home, work, todo_file) = setup_proj(&tmp, &claimed);
    let before = fs::read(&todo_file).unwrap();

    let refused = run_at_now(
        &home,
        &work,
        &[
            "--json",
            "--agent",
            "alice",
            "set",
            "T-001",
            "--summary",
            "not mine",
        ],
    );
    assert_eq!(refused.status.code(), Some(1));
    assert_eq!(parse_json(&refused.stdout)["error"]["code"], "NOT_OWNER");
    assert_eq!(fs::read(&todo_file).unwrap(), before);
}

#[test]
fn split_children_take_the_summary_from_their_json_lines() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, BASE);

    let split = run_stdin(
        &home,
        &work,
        &[
            "--json",
            "--agent",
            "alice",
            "split",
            "T-001",
            "--from",
            "-",
            "--goal",
            "the renderer draws the scene",
        ],
        "{\"ref\":\"clear\",\"title\":\"Clear the buffer\",\"priority\":\"P2\",\"difficulty\":\"2\",\"why\":\"the frame starts empty\",\"summary\":\"Clear the picture before each frame.\"}\n\
{\"title\":\"Draw the triangle\",\"priority\":\"P2\",\"difficulty\":\"2\",\"depends\":\"@clear\",\"summary\":\"Draw one triangle on the picture.\"}\n",
    );
    assert_eq!(
        split.status.code(),
        Some(0),
        "stderr: {}",
        stderr_text(&split)
    );

    let text = read_todo(&work);
    assert!(
        text.contains(
            "- milestone: T-001\n- why: the frame starts empty\n- summary: Clear the picture before each frame.\n"
        ),
        "{text}"
    );
    assert!(
        text.contains(
            "- milestone: T-001\n- summary: Draw one triangle on the picture.\n- depends: T-002\n"
        ),
        "{text}"
    );

    let shown = run_at_now(&home, &work, &["--json", "show", "T-003"]);
    assert_eq!(
        parse_json(&shown.stdout)["data"]["summary"],
        "Draw one triangle on the picture."
    );
}

#[test]
fn a_refused_split_with_a_summary_child_leaves_the_file_alone() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, BASE);
    let before = fs::read(&todo_file).unwrap();

    // A child that names a section is refused before anything is written (R-SPLIT-1).
    let split = run_stdin(
        &home,
        &work,
        &[
            "--json",
            "--agent",
            "alice",
            "split",
            "T-001",
            "--from",
            "-",
            "--goal",
            "the renderer draws the scene",
        ],
        "{\"title\":\"Stray child\",\"section\":\"Tasks\",\"priority\":\"P2\",\"difficulty\":\"2\",\"summary\":\"Refused.\"}\n",
    );
    assert_eq!(
        split.status.code(),
        Some(1),
        "stderr: {}",
        stderr_text(&split)
    );
    assert_eq!(fs::read(&todo_file).unwrap(), before);
}
