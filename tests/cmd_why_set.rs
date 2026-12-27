//! CLI tests for changing the `why` field with `todo set`.

mod common;
#[path = "support/why.rs"]
mod why_support;

use common::{parse_json, read_todo, setup_proj, stderr_text};
use std::fs;
use tempfile::TempDir;
use why_support::{BASE, TRICKY, run_at_now, run_stdin, stamped};

#[test]
fn set_why_inserts_after_area_replaces_in_place_and_unsets() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, BASE);

    // No `why` yet: the line goes after the combined priority line, before `problem`.
    let set = run_at_now(
        &home,
        &work,
        &[
            "--json",
            "--agent",
            "alice",
            "set",
            "T-001",
            "--why",
            "a frame must come out first",
        ],
    );
    assert_eq!(set.status.code(), Some(0), "stderr: {}", stderr_text(&set));
    assert_eq!(
        parse_json(&set.stdout)["data"]["why"],
        "a frame must come out first"
    );
    let with_why = BASE.replace(
        "- problem:",
        "- why: a frame must come out first\n- problem:",
    );
    assert_eq!(read_todo(&work), stamped(&with_why));

    // A second `set` replaces the line where it stands.
    let again = run_at_now(
        &home,
        &work,
        &[
            "--agent",
            "alice",
            "set",
            "T-001",
            "--why",
            "the frame is the first goal",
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
        stamped(&with_why.replace(
            "- why: a frame must come out first",
            "- why: the frame is the first goal"
        ))
    );

    // `--unset why` removes only that line: the file is the original again.
    let unset = run_at_now(
        &home,
        &work,
        &["--agent", "alice", "set", "T-001", "--unset", "why"],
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
fn set_why_is_refused_for_a_task_another_agent_holds_and_leaves_the_file_alone() {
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
            "--json", "--agent", "alice", "set", "T-001", "--why", "not mine",
        ],
    );
    assert_eq!(refused.status.code(), Some(1));
    assert_eq!(parse_json(&refused.stdout)["error"]["code"], "NOT_OWNER");
    assert_eq!(fs::read(&todo_file).unwrap(), before);
}

#[test]
fn set_why_reads_stdin_and_an_at_file() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_proj(&tmp, BASE);

    // `set --why -` reads standard input.
    let from_stdin = run_stdin(
        &home,
        &work,
        &["--json", "--agent", "alice", "set", "T-001", "--why", "-"],
        TRICKY,
    );
    assert_eq!(
        from_stdin.status.code(),
        Some(0),
        "stderr: {}",
        stderr_text(&from_stdin)
    );
    assert_eq!(parse_json(&from_stdin.stdout)["data"]["why"], TRICKY);

    // `set --why @path` reads a UTF-8 file with a byte-order mark from a folder with spaces and `é`.
    let sub = work.join("my notes café");
    fs::create_dir_all(&sub).unwrap();
    let msg_file = sub.join("why.txt");
    fs::write(&msg_file, "\u{feff}Replaced from a file\n").unwrap();
    let at_arg = format!("@{}", msg_file.display());
    let from_file = run_at_now(
        &home,
        &work,
        &[
            "--json", "--agent", "alice", "set", "T-001", "--why", &at_arg,
        ],
    );
    assert_eq!(
        from_file.status.code(),
        Some(0),
        "stderr: {}",
        stderr_text(&from_file)
    );
    assert_eq!(
        parse_json(&from_file.stdout)["data"]["why"],
        "Replaced from a file"
    );
    assert_eq!(
        read_todo(&work).matches("- why: ").count(),
        1,
        "one why line after two sets"
    );
}
