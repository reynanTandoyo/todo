//! Integration tests for the `difficulty` field (T-108; R-WRITE-18, R-READ-1, R-READ-3, R-CFG-2).
//!
//! The helpers panic on setup failures, which is acceptable in test code (see `tests/common`).

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;
#[path = "support/difficulty.rs"]
mod difficulty_support;

use common::{
    clean_todo_command, parse_json, read_text, read_todo, run_todo, setup_proj, stderr_text,
    stdout_text, write_toml,
};
use difficulty_support::{MARKER, doc, ok, refused};
use std::io::Write;
use std::path::Path;
use std::process::{Output, Stdio};
use tempfile::TempDir;

/// The same file after a write: migrated to the current format (R-MIG-1), with the running tool stamp
/// directly after the format line (R-VER-1).
fn written(body: &str) -> String {
    format!(
        "{MARKER}\n<!-- todo-format: 3 -->\n<!-- todo-tool: {} -->\n\n## Tasks\n\n{body}",
        env!("CARGO_PKG_VERSION")
    )
}

/// Runs `todo` with `args`, feeding `input` on standard input.
fn run_stdin(home: &Path, work: &Path, args: &[&str], input: &str) -> Output {
    let mut child = clean_todo_command(home, work)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn todo");
    child
        .stdin
        .as_mut()
        .expect("todo stdin")
        .write_all(input.as_bytes())
        .expect("write todo stdin");
    child.wait_with_output().expect("wait for todo")
}

#[test]
fn add_writes_difficulty_on_the_combined_line_right_after_priority() {
    let tmp = TempDir::new().unwrap();
    let (home, work, file) = setup_proj(&tmp, &doc(""));

    ok(
        &home,
        &work,
        &[
            "--agent",
            "t-agent",
            "add",
            "--title",
            "Parse the config",
            "--priority",
            "P1",
            "--difficulty",
            "4",
            "--type",
            "feature",
            "--area",
            "cli",
        ],
    );
    let text = read_text(&file);
    assert!(
        text.contains(
            "### T-001 · Parse the config\n- status: open\n- owner: —\n\
             - priority: P1 · difficulty: 4 · type: feature · area: cli\n"
        ),
        "{text}"
    );
}

#[test]
fn add_takes_difficulty_from_field_case_insensitively_and_refuses_unknown_values() {
    let tmp = TempDir::new().unwrap();
    let (home, work, file) = setup_proj(&tmp, &doc(""));

    ok(
        &home,
        &work,
        &[
            "--agent",
            "t-agent",
            "add",
            "--title",
            "Field spelling",
            "--priority",
            "P2",
            "--field",
            "difficulty=2",
        ],
    );
    assert!(
        read_todo(&work).contains("- priority: P2 · difficulty: 2\n"),
        "value is written in its configured spelling"
    );

    let before = read_text(&file);
    let out = refused(
        &home,
        &work,
        &[
            "--json",
            "--agent",
            "t-agent",
            "add",
            "--title",
            "Too hard to name",
            "--priority",
            "P1",
            "--difficulty",
            "extreme",
        ],
    );
    assert_eq!(parse_json(&out.stdout)["error"]["code"], "BAD_VALUE");
    assert_eq!(
        read_text(&file),
        before,
        "a refused add leaves TODO.md alone"
    );
}

#[test]
fn set_edits_difficulty_in_place_on_the_combined_line_and_unsets_it() {
    let tmp = TempDir::new().unwrap();
    let body = "### T-001 · Parse the config\n- status: open\n- owner: —\n\
                - priority: P1 · type: bug · area: ui\n";
    let (home, work, file) = setup_proj(&tmp, &doc(body));

    ok(
        &home,
        &work,
        &["--agent", "t-agent", "set", "T-001", "--difficulty", "2"],
    );
    assert_eq!(
        read_text(&file),
        written(
            "### T-001 · Parse the config\n- status: open\n- owner: —\n\
             - priority: P1 · difficulty: 2 · type: bug · area: ui\n"
        )
    );

    ok(
        &home,
        &work,
        &["--agent", "t-agent", "set", "T-001", "--difficulty", "4"],
    );
    assert!(read_todo(&work).contains("- priority: P1 · difficulty: 4 · type: bug · area: ui\n"));

    ok(
        &home,
        &work,
        &[
            "--agent",
            "t-agent",
            "set",
            "T-001",
            "--unset",
            "difficulty",
        ],
    );
    assert_eq!(
        read_text(&file),
        written(body),
        "unsetting restores the original bytes"
    );
}

#[test]
fn new_difficulty_and_type_follow_the_field_order_of_format_md() {
    let tmp = TempDir::new().unwrap();
    let body =
        "### T-001 · Parse the config\n- status: open\n- owner: —\n- priority: P2 · area: docs\n";
    let (home, work, _) = setup_proj(&tmp, &doc(body));

    ok(
        &home,
        &work,
        &[
            "--agent",
            "t-agent",
            "set",
            "T-001",
            "--type",
            "feature",
            "--difficulty",
            "3",
        ],
    );
    assert!(
        read_todo(&work).contains("- priority: P2 · difficulty: 3 · type: feature · area: docs\n"),
        "{}",
        read_todo(&work)
    );
}

#[test]
fn difficulty_on_its_own_line_is_read_and_edited_in_place() {
    let tmp = TempDir::new().unwrap();
    let body = "### T-001 · Parse the config\n- status: open\n- owner: —\n\
                - priority: P1\n- difficulty: 4\n";
    let (home, work, file) = setup_proj(&tmp, &doc(body));

    let show = ok(&home, &work, &["--json", "show", "T-001"]);
    assert_eq!(parse_json(&show.stdout)["data"]["difficulty"], "4");

    ok(
        &home,
        &work,
        &["--agent", "t-agent", "set", "T-001", "--difficulty", "2"],
    );
    assert_eq!(
        read_text(&file),
        written(
            "### T-001 · Parse the config\n- status: open\n- owner: —\n\
             - priority: P1\n- difficulty: 2\n"
        )
    );

    ok(
        &home,
        &work,
        &[
            "--agent",
            "t-agent",
            "set",
            "T-001",
            "--unset",
            "difficulty",
        ],
    );
    assert_eq!(
        read_text(&file),
        written("### T-001 · Parse the config\n- status: open\n- owner: —\n- priority: P1\n")
    );
}

#[test]
fn repeated_difficulty_blocks_writes_to_that_task() {
    let tmp = TempDir::new().unwrap();
    let body = "### T-001 · Parse the config\n- status: open\n- owner: —\n\
                - priority: P1 · difficulty: 2\n- difficulty: 4\n";
    let (home, work, file) = setup_proj(&tmp, &doc(body));
    let before = read_text(&file);

    let out = run_todo(
        &home,
        &work,
        &["--agent", "t-agent", "set", "T-001", "--priority", "P0"],
        &[],
    )
    .unwrap();
    assert!(!out.status.success(), "a repeated field blocks the write");
    assert_eq!(read_text(&file), before);
}

#[test]
fn add_from_and_apply_write_difficulty_and_refuse_unknown_values() {
    let tmp = TempDir::new().unwrap();
    let body = "### T-001 · Existing task\n- status: open\n- owner: —\n- priority: P1\n";
    let (home, work, file) = setup_proj(&tmp, &doc(body));

    let out = run_stdin(
        &home,
        &work,
        &["--agent", "t-agent", "add", "--from", "-"],
        "{\"title\":\"From file\",\"priority\":\"P1\",\"difficulty\":\"3\",\"section\":\"Tasks\"}\n",
    );
    assert!(out.status.success(), "{}", stderr_text(&out));
    assert!(
        read_todo(&work).contains(
            "### T-002 · From file\n- status: open\n- owner: —\n- priority: P1 · difficulty: 3\n"
        ),
        "{}",
        read_todo(&work)
    );

    let before = read_text(&file);
    let out = run_stdin(
        &home,
        &work,
        &["--json", "--agent", "t-agent", "add", "--from", "-"],
        "{\"title\":\"Bad one\",\"priority\":\"P1\",\"difficulty\":\"huge\",\"section\":\"Tasks\"}\n",
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(parse_json(&out.stdout)["error"]["code"], "BAD_VALUE");
    assert_eq!(read_text(&file), before);

    let out = run_stdin(
        &home,
        &work,
        &["--agent", "t-agent", "apply", "-"],
        "{\"op\":\"set\",\"task\":\"T-001\",\"difficulty\":\"4\"}\n\
         {\"op\":\"add\",\"title\":\"Via apply\",\"priority\":\"P2\",\"difficulty\":\"2\",\"section\":\"Tasks\"}\n",
    );
    assert!(out.status.success(), "{}", stderr_text(&out));
    let text = read_todo(&work);
    assert!(text.contains("- priority: P1 · difficulty: 4\n"), "{text}");
    assert!(text.contains("### T-003 · Via apply\n"), "{text}");
    assert!(text.contains("- priority: P2 · difficulty: 2\n"), "{text}");

    let before = read_text(&file);
    let out = run_stdin(
        &home,
        &work,
        &["--agent", "t-agent", "apply", "-"],
        "{\"op\":\"set\",\"task\":\"T-001\",\"priority\":\"P0\",\"difficulty\":\"huge\"}\n",
    );
    assert_eq!(out.status.code(), Some(1));
    assert_eq!(read_text(&file), before, "a refused apply changes nothing");
}

#[test]
fn todo_toml_sets_the_allowed_difficulties_and_their_order() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, &doc(""));
    write_toml(&work, "difficulties = [\"trivial\", \"tough\"]\n");

    let out = refused(
        &home,
        &work,
        &[
            "--json",
            "--agent",
            "t-agent",
            "add",
            "--title",
            "Old word",
            "--priority",
            "P1",
            "--difficulty",
            "2",
        ],
    );
    assert_eq!(parse_json(&out.stdout)["error"]["code"], "BAD_VALUE");

    ok(
        &home,
        &work,
        &[
            "--agent",
            "t-agent",
            "add",
            "--title",
            "Tough one",
            "--priority",
            "P1",
            "--difficulty",
            "TOUGH",
        ],
    );
    ok(
        &home,
        &work,
        &[
            "--agent",
            "t-agent",
            "add",
            "--title",
            "Trivial one",
            "--priority",
            "P2",
            "--difficulty",
            "trivial",
            "--why",
            "the reason for the work",
            "--accept",
            "the result is visible",
            "--steps",
            "open the file",
            "--verify",
            "cargo test",
            "--files",
            "src/lib.rs",
        ],
    );
    // `trivial` is the easiest value, which is the target level: its task is handed out only with
    // its detail complete (R-DETAIL-2), so this one has all of it. `tough` is not within `trivial`.
    let next = ok(
        &home,
        &work,
        &["--json", "next", "--max-difficulty", "trivial"],
    );
    assert_eq!(
        parse_json(&next.stdout)["data"]["task"]["title"],
        "Trivial one"
    );

    let out = refused(&home, &work, &["list", "--difficulty", "hard"]);
    let text = format!("{}{}", stdout_text(&out), stderr_text(&out));
    assert!(text.contains("invalid difficulty 'hard'"), "{text}");
}

#[test]
fn todo_toml_refuses_an_empty_difficulties_list_and_can_require_difficulty() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, &doc(""));

    write_toml(&work, "difficulties = []\n");
    let out = refused(&home, &work, &["list"]);
    let text = format!("{}{}", stdout_text(&out), stderr_text(&out));
    assert!(text.contains("difficulties must not be empty"), "{text}");

    write_toml(&work, "required_fields = [\"priority\", \"difficulty\"]\n");
    let out = refused(
        &home,
        &work,
        &[
            "--json",
            "--agent",
            "t-agent",
            "add",
            "--title",
            "Needs a level",
            "--priority",
            "P1",
        ],
    );
    assert_eq!(parse_json(&out.stdout)["error"]["code"], "MISSING_FIELD");
}

#[test]
fn difficulty_is_kept_when_the_priority_line_is_created_or_removed() {
    let tmp = TempDir::new().unwrap();
    let body = "### T-001 · Parse the config\n- status: open\n- owner: —\n";
    let (home, work, file) = setup_proj(&tmp, &doc(body));

    // No priority line yet: priority and difficulty share one new line, in order.
    ok(
        &home,
        &work,
        &[
            "--agent",
            "t-agent",
            "set",
            "T-001",
            "--difficulty",
            "4",
            "--priority",
            "P1",
        ],
    );
    assert_eq!(
        read_text(&file),
        written(
            "### T-001 · Parse the config\n- status: open\n- owner: —\n- priority: P1 · difficulty: 4\n"
        )
    );

    // Removing the priority moves the difficulty to its own line.
    ok(
        &home,
        &work,
        &["--agent", "t-agent", "set", "T-001", "--unset", "priority"],
    );
    assert_eq!(
        read_text(&file),
        written("### T-001 · Parse the config\n- status: open\n- owner: —\n- difficulty: 4\n")
    );
}
