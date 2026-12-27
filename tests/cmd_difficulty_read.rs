//! CLI tests for reading the difficulty: `list`, `next`, `show`, `schema` and `check`.

#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;
#[path = "support/difficulty.rs"]
mod difficulty_support;

use common::{parse_json, read_todo, run_todo, setup_proj, stderr_text, stdout_text};
use difficulty_support::{doc, ok, refused};
use tempfile::TempDir;

/// The `- status:` value of task `id` in `text`.
fn status_of(text: &str, id: &str) -> String {
    let heading = format!("### {id} ·");
    let block = text.split(heading.as_str()).nth(1).expect("task heading");
    block
        .lines()
        .find_map(|line| line.strip_prefix("- status: "))
        .expect("status line")
        .to_string()
}

/// The whitespace-separated columns of the `list` line that starts with `id`.
fn list_columns(stdout: &str, id: &str) -> Vec<String> {
    let line = stdout
        .lines()
        .find(|l| l.starts_with(id))
        .unwrap_or_else(|| panic!("no list line for {id}:\n{stdout}"));
    line.split_whitespace().map(str::to_string).collect()
}

#[test]
fn list_filters_by_difficulty_and_shows_the_column_only_when_used() {
    let tmp = TempDir::new().unwrap();
    let body = "### T-001 · Easy one\n- status: open\n- priority: P1 · difficulty: 2\n\n\
                ### T-002 · Hard one\n- status: open\n- priority: P1 · difficulty: 4\n\n\
                ### T-003 · No level\n- status: open\n- priority: P2\n\n\
                ### T-004 · Hand written\n- status: open\n- priority: P2\n- difficulty: extreme\n";
    let (home, work, file) = setup_proj(&tmp, &doc(body));

    let all = stdout_text(&ok(&home, &work, &["list"]));
    assert_eq!(
        list_columns(&all, "T-001")[..4],
        ["T-001", "P1", "2", "open"],
        "{all}"
    );
    assert_eq!(
        list_columns(&all, "T-003")[..4],
        ["T-003", "P2", "-", "open"],
        "{all}"
    );
    assert_eq!(
        list_columns(&all, "T-004")[..4],
        ["T-004", "P2", "extreme", "open"],
        "{all}"
    );

    let hard = stdout_text(&ok(&home, &work, &["list", "--difficulty", "4"]));
    assert!(hard.contains("T-002") && !hard.contains("T-001"), "{hard}");
    assert!(hard.contains("1 task"), "{hard}");

    let two = stdout_text(&ok(&home, &work, &["list", "--difficulty", "2,4"]));
    assert!(two.contains("2 tasks"), "{two}");

    let json = parse_json(&ok(&home, &work, &["--json", "list", "--difficulty", "4"]).stdout);
    assert_eq!(json["data"]["count"], 1);
    assert_eq!(json["data"]["tasks"][0]["id"], "T-002");
    assert_eq!(json["data"]["tasks"][0]["difficulty"], "4");

    let all_json = parse_json(&ok(&home, &work, &["--json", "list"]).stdout);
    assert!(
        all_json["data"]["tasks"][2]["difficulty"].is_null(),
        "a task without difficulty shows null"
    );

    let where_json =
        parse_json(&ok(&home, &work, &["--json", "list", "--where", "difficulty=4"]).stdout);
    assert_eq!(where_json["data"]["count"], 1);

    let out = refused(&home, &work, &["--json", "list", "--difficulty", "extreme"]);
    assert_eq!(parse_json(&out.stdout)["error"]["code"], "BAD_VALUE");

    // Without any difficulty on the listed tasks the column is left out.
    std::fs::write(
        file,
        doc("### T-003 · No level\n- status: open\n- priority: P2\n"),
    )
    .unwrap();
    let plain = stdout_text(&ok(&home, &work, &["list"]));
    assert_eq!(
        list_columns(&plain, "T-003")[..3],
        ["T-003", "P2", "open"],
        "{plain}"
    );
}

#[test]
fn next_hands_out_only_matching_difficulties_and_keeps_the_priority_order() {
    let tmp = TempDir::new().unwrap();
    let body = "### T-001 · Hard and urgent\n- status: open\n- priority: P0 · difficulty: 4\n\n\
                ### T-002 · Urgent without a level\n- status: open\n- priority: P1\n\n\
                ### T-003 · Easy P1\n- status: open\n- priority: P1 · difficulty: 2\n\n\
                ### T-004 · Medium P2\n- status: open\n- priority: P2 · difficulty: 3\n";
    let (home, work, file) = setup_proj(&tmp, &doc(body));

    let picked = |args: &[&str]| -> serde_json::Value {
        let mut full = vec!["--json", "next"];
        full.extend_from_slice(args);
        parse_json(&ok(&home, &work, &full).stdout)["data"]["task"]["id"].clone()
    };

    // Difficulty does not change the order: the P0 task comes first whatever its difficulty.
    assert_eq!(picked(&[]), "T-001");
    assert_eq!(picked(&["--difficulty", "3"]), "T-004");
    assert_eq!(picked(&["--difficulty", "4,3"]), "T-001");
    // T-002 is earlier in the file and P1, but has no difficulty, so a difficulty option skips it.
    assert_eq!(picked(&["--max-difficulty", "2"]), "T-003");
    assert_eq!(picked(&["--max-difficulty", "3"]), "T-003");
    assert_eq!(picked(&["--max-difficulty", "4"]), "T-001");
    assert_eq!(
        picked(&["--difficulty", "2", "--max-difficulty", "3"]),
        "T-003"
    );

    for args in [
        &["--difficulty", "extreme"][..],
        &["--max-difficulty", "extreme"][..],
    ] {
        let mut full = vec!["--json", "next"];
        full.extend_from_slice(args);
        let out = refused(&home, &work, &full);
        assert_eq!(parse_json(&out.stdout)["error"]["code"], "BAD_VALUE");
    }

    // A task without difficulty is never handed out, with or without a difficulty option (R-LEVEL-1).
    let only_plain = "### T-009 · Plain task\n- status: open\n- priority: P1\n";
    std::fs::write(&file, doc(only_plain)).unwrap();
    assert!(picked(&[]).is_null());
    assert!(picked(&["--max-difficulty", "4"]).is_null());
    assert!(picked(&["--difficulty", "2"]).is_null());
}

#[test]
fn next_claim_takes_only_tasks_within_the_difficulty_and_keeps_own_claims_to_match() {
    let tmp = TempDir::new().unwrap();
    let body = "### T-001 · Hard and urgent\n- status: open\n- priority: P0 · difficulty: 4\n\n\
                ### T-002 · Easy P1\n- status: open\n- priority: P1 · difficulty: 2\n\n\
                ### T-003 · Medium P2\n- status: open\n- priority: P2 · difficulty: 3\n";
    let (home, work, _) = setup_proj(&tmp, &doc(body));

    let claimed = parse_json(
        &ok(
            &home,
            &work,
            &[
                "--json",
                "--agent",
                "alice",
                "next",
                "--claim",
                "--max-difficulty",
                "3",
            ],
        )
        .stdout,
    );
    assert_eq!(claimed["data"]["task"]["id"], "T-002");
    let text = read_todo(&work);
    assert_eq!(status_of(&text, "T-002"), "claimed");
    assert_eq!(status_of(&text, "T-001"), "open");

    // Alice's own claim (easy) is within `easy`, so `next` returns it again.
    let own = parse_json(
        &ok(
            &home,
            &work,
            &[
                "--json",
                "--agent",
                "alice",
                "next",
                "--max-difficulty",
                "2",
            ],
        )
        .stdout,
    );
    assert_eq!(own["data"]["task"]["id"], "T-002");
    assert_eq!(own["data"]["already_claimed"], true);

    // Her claim is easy, so it is not the answer for `--difficulty hard`: the hard task is.
    let other = parse_json(
        &ok(
            &home,
            &work,
            &["--json", "--agent", "alice", "next", "--difficulty", "4"],
        )
        .stdout,
    );
    assert_eq!(other["data"]["task"]["id"], "T-001");
    assert_eq!(other["data"]["already_claimed"], false);
}

#[test]
fn show_json_and_schema_list_difficulty() {
    let tmp = TempDir::new().unwrap();
    let body = "### T-001 · Parse the config\n- status: open\n- owner: —\n- priority: P1 · difficulty: 4\n";
    let (home, work, _) = setup_proj(&tmp, &doc(body));

    let show = parse_json(&ok(&home, &work, &["--json", "show", "T-001"]).stdout);
    assert_eq!(show["data"]["difficulty"], "4");

    let schema = parse_json(&ok(&home, &work, &["--json", "schema"]).stdout);
    let fields: Vec<&str> = schema["data"]["task"]["fields"]
        .as_array()
        .expect("task fields")
        .iter()
        .filter_map(|f| f.as_str())
        .collect();
    assert!(fields.contains(&"difficulty"), "{fields:?}");
}

#[test]
fn check_warns_about_a_difficulty_that_is_not_configured_as_it_does_for_type_and_area() {
    let tmp = TempDir::new().unwrap();
    let body = "### T-001 · Combined level\n- status: open\n- owner: —\n- priority: P1 · difficulty: extreme\n\n\
                ### T-002 · Own line level\n- status: open\n- owner: —\n- priority: P2\n- difficulty: Huge\n\n\
                ### T-003 · Configured spelling\n- status: open\n- owner: —\n- priority: P2 · difficulty: 4\n";
    let (home, work, _) = setup_proj(&tmp, &doc(body));

    let out = run_todo(&home, &work, &["check"], &[]).unwrap();
    let text = format!("{}{}", stdout_text(&out), stderr_text(&out));
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(
        text.contains("T-001: difficulty \"extreme\" is not in configured difficulties"),
        "{text}"
    );
    assert!(
        text.contains("T-002: difficulty \"Huge\" is not in configured difficulties"),
        "{text}"
    );
    assert!(
        !text.contains("T-003: difficulty"),
        "a configured difficulty in another case is not reported: {text}"
    );
}
