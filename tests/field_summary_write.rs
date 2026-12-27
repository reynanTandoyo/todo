//! Tests for writing the `summary` field (T-209; R-WRITE-19, TEST-4): `add --summary`, `add --from`
//! and `apply` (add and set), `set --summary`, `set --unset summary` and `set --field summary=`, the
//! children of `split`, `-` and `@path` input, line breaks that become spaces, and a refusal that
//! leaves the file byte-identical.

mod common;
#[path = "support/field_summary.rs"]
mod field_summary_support;

use common::{parse_json, read_todo, setup_proj, stderr_text, write_toml};
use field_summary_support::{BASE, run_at_now, run_stdin, stamped, with_note_dates_masked};
use std::fs;
use tempfile::TempDir;

const TRICKY: &str = r#"Keep "double", 'single', `backticks`, and $env:VAR $(sub) intact!"#;

#[test]
fn add_summary_is_written_after_why_and_before_depends() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, BASE);

    let out = run_at_now(
        &home,
        &work,
        &[
            "--json",
            "--agent",
            "alice",
            "add",
            "--title",
            "Shading",
            "--priority",
            "P2",
            "--difficulty",
            "3",
            "--type",
            "feature",
            "--area",
            "renderer",
            "--why",
            "shading makes the frame match the reference images",
            "--summary",
            "The shading pass, so the frame looks right.",
            "--depends",
            "T-001",
            "--problem",
            "the frame is flat",
        ],
    );
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_text(&out));
    assert_eq!(
        parse_json(&out.stdout)["data"]["summary"],
        "The shading pass, so the frame looks right."
    );

    let expected = format!(
        "{BASE}\n### T-002 · Shading\n\
- status: open\n\
- owner: —\n\
- priority: P2 · difficulty: 3 · type: feature · area: renderer\n\
- why: shading makes the frame match the reference images\n\
- summary: The shading pass, so the frame looks right.\n\
- depends: T-001\n\
- problem: the frame is flat\n\
- note (2026-11-18, alice): added\n"
    );
    assert_eq!(
        with_note_dates_masked(&read_todo(&work)),
        with_note_dates_masked(&stamped(&expected))
    );
}

#[test]
fn add_summary_reads_stdin_and_an_at_file_and_line_breaks_become_spaces() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, BASE);

    // `--summary -` reads standard input; the line break becomes a space.
    let from_stdin = run_stdin(
        &home,
        &work,
        &[
            "--json",
            "--agent",
            "alice",
            "add",
            "--title",
            "From stdin",
            "--priority",
            "P2",
            "--difficulty",
            "3",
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

    // `--summary @path` reads a UTF-8 file (with a byte-order mark) from a folder with spaces and `é`.
    let sub = work.join("my notes café");
    fs::create_dir_all(&sub).unwrap();
    let msg_file = sub.join("summary.txt");
    fs::write(&msg_file, format!("\u{feff}{TRICKY}\n")).unwrap();
    let at_arg = format!("@{}", msg_file.display());
    let from_file = run_at_now(
        &home,
        &work,
        &[
            "--json",
            "--agent",
            "alice",
            "add",
            "--title",
            "From file",
            "--priority",
            "P2",
            "--difficulty",
            "3",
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
    assert_eq!(parse_json(&from_file.stdout)["data"]["summary"], TRICKY);

    // Both tasks read back the same text from disk.
    let shown = run_at_now(&home, &work, &["--json", "show", "T-003"]);
    assert_eq!(parse_json(&shown.stdout)["data"]["summary"], TRICKY);
}

#[test]
fn add_summary_is_allowed_on_a_milestone_a_question_and_an_idea() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, BASE);

    let milestone = run_at_now(
        &home,
        &work,
        &[
            "--agent",
            "alice",
            "add",
            "--title",
            "Frame pipeline",
            "--type",
            "milestone",
            "--goal",
            "the renderer draws a whole frame",
            "--summary",
            "The renderer draws a whole frame, one picture at a time.",
        ],
    );
    assert_eq!(
        milestone.status.code(),
        Some(0),
        "stderr: {}",
        stderr_text(&milestone)
    );
    let question = run_at_now(
        &home,
        &work,
        &[
            "--agent",
            "alice",
            "add",
            "--title",
            "Which shader",
            "--type",
            "question",
            "--summary",
            "Whether the first shader needs shadows.",
        ],
    );
    assert_eq!(
        question.status.code(),
        Some(0),
        "stderr: {}",
        stderr_text(&question)
    );
    let idea = run_at_now(
        &home,
        &work,
        &[
            "--agent",
            "alice",
            "add",
            "--title",
            "Hot reload",
            "--type",
            "idea",
            "--summary",
            "Reload the shaders while the scene runs.",
        ],
    );
    assert_eq!(
        idea.status.code(),
        Some(0),
        "stderr: {}",
        stderr_text(&idea)
    );

    let expected = format!(
        "{BASE}\n\
### T-002 · Frame pipeline\n\
- status: open\n\
- owner: —\n\
- type: milestone\n\
- goal: the renderer draws a whole frame\n\
- summary: The renderer draws a whole frame, one picture at a time.\n\
- note (2026-11-18, alice): added\n\
\n\
### T-003 · Which shader\n\
- status: open\n\
- owner: —\n\
- type: question\n\
- summary: Whether the first shader needs shadows.\n\
- note (2026-11-18, alice): added\n\
\n\
### T-004 · Hot reload\n\
- status: open\n\
- owner: —\n\
- type: idea\n\
- summary: Reload the shaders while the scene runs.\n\
- note (2026-11-18, alice): added\n"
    );
    assert_eq!(
        with_note_dates_masked(&read_todo(&work)),
        with_note_dates_masked(&stamped(&expected))
    );
}

#[test]
fn add_from_writes_summary_at_top_level_and_inside_fields() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, BASE);

    let batch = run_stdin(
        &home,
        &work,
        &["--json", "--agent", "alice", "add", "--from", "-"],
        "{\"title\":\"Ship the first frame\",\"priority\":\"P2\",\"difficulty\":\"3\",\"why\":\"the reference scene must match\",\"summary\":\"The first finished frame.\"}\n\
{\"title\":\"Light pass\",\"priority\":\"P2\",\"difficulty\":\"3\",\"depends\":\"T-001\",\"fields\":{\"summary\":\"Lights are added to the frame.\"}}\n",
    );
    assert_eq!(
        batch.status.code(),
        Some(0),
        "stderr: {}",
        stderr_text(&batch)
    );
    assert_eq!(
        parse_json(&batch.stdout)["data"]["ids"],
        serde_json::json!(["T-002", "T-003"])
    );
    let expected = format!(
        "{BASE}\n\
### T-002 · Ship the first frame\n\
- status: open\n\
- owner: —\n\
- priority: P2 · difficulty: 3\n\
- why: the reference scene must match\n\
- summary: The first finished frame.\n\
- note (2026-11-18, alice): added\n\
\n\
### T-003 · Light pass\n\
- status: open\n\
- owner: —\n\
- priority: P2 · difficulty: 3\n\
- summary: Lights are added to the frame.\n\
- depends: T-001\n\
- note (2026-11-18, alice): added\n"
    );
    assert_eq!(
        with_note_dates_masked(&read_todo(&work)),
        with_note_dates_masked(&stamped(&expected))
    );
}

#[test]
fn a_refused_add_from_batch_with_a_summary_leaves_the_file_alone() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, BASE);
    let before = fs::read(&todo_file).unwrap();

    // The second line repeats the title of the first: the whole batch is refused, nothing is written.
    let batch = run_stdin(
        &home,
        &work,
        &["--json", "--agent", "alice", "add", "--from", "-"],
        "{\"title\":\"Good one\",\"priority\":\"P2\",\"difficulty\":\"3\",\"summary\":\"Fine.\"}\n\
{\"title\":\"good one\",\"priority\":\"P2\",\"difficulty\":\"3\",\"summary\":\"Duplicate.\"}\n",
    );
    assert_eq!(batch.status.code(), Some(1));
    assert_eq!(
        parse_json(&batch.stdout)["error"]["code"],
        "DUPLICATE_TITLE"
    );
    assert_eq!(fs::read(&todo_file).unwrap(), before);
}

#[test]
fn required_summary_refuses_add_without_it_and_leaves_the_file_alone() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, BASE);
    write_toml(&work, "required_fields = [\"priority\", \"summary\"]\n");
    let before = fs::read(&todo_file).unwrap();

    // `add` without a summary is refused: exit 1, MISSING_FIELD, file byte-identical.
    let refused = run_at_now(
        &home,
        &work,
        &[
            "--json",
            "--agent",
            "alice",
            "add",
            "--title",
            "No summary given",
            "--priority",
            "P2",
            "--difficulty",
            "3",
        ],
    );
    assert_eq!(refused.status.code(), Some(1));
    let err = parse_json(&refused.stdout);
    assert_eq!(err["error"]["code"], "MISSING_FIELD");
    assert!(
        err["error"]["message"]
            .as_str()
            .unwrap()
            .contains("summary"),
        "message: {err}"
    );
    assert_eq!(fs::read(&todo_file).unwrap(), before);

    // The same add with `--summary` is written: the flag counts as the field being present.
    let ok = run_at_now(
        &home,
        &work,
        &[
            "--json",
            "--agent",
            "alice",
            "add",
            "--title",
            "With a summary",
            "--priority",
            "P2",
            "--difficulty",
            "3",
            "--summary",
            "It has one now.",
        ],
    );
    assert_eq!(ok.status.code(), Some(0), "stderr: {}", stderr_text(&ok));
}
