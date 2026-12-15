//! Integration tests for `todo list` (T-020; R-READ-1, R-READ-4).

mod common;

use common::{parse_json, setup_fixture_proj, stderr_text, stdout_text};

use std::fs;

use tempfile::TempDir;

#[test]
fn list_hides_done_and_dropped_by_default_and_prints_count() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_fixture_proj(&tmp, "clean_basic.md");

    let out = common::run_todo(
        &home,
        &work,
        &["list"],
        &[("TODO_TEST_NOW", "2026-11-15T15:00:00+01:00")],
    )
    .unwrap();
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let stdout = stdout_text(&out);
    assert!(stdout.contains("T-001"), "stdout:\n{stdout}");
    assert!(stdout.contains("T-002"), "stdout:\n{stdout}");
    assert!(stdout.contains("T-003"), "stdout:\n{stdout}");
    assert!(stdout.contains("T-006"), "stdout:\n{stdout}");
    assert!(!stdout.contains("T-004"), "done task leaked:\n{stdout}");
    assert!(!stdout.contains("T-005"), "dropped task leaked:\n{stdout}");
    assert!(stdout.contains("4 tasks"), "stdout:\n{stdout}");
}

#[test]
fn list_status_filter_supports_comma_list_all_and_rejects_invalid() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_fixture_proj(&tmp, "clean_basic.md");

    let out_done_drop = common::run_todo(
        &home,
        &work,
        &["--json", "list", "--status", "done,dropped"],
        &[],
    )
    .unwrap();
    assert!(out_done_drop.status.success());
    let parsed: serde_json::Value = parse_json(&out_done_drop.stdout);
    assert_eq!(parsed["data"]["count"], 2);
    let ids: Vec<&str> = parsed["data"]["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, vec!["T-004", "T-005"]);

    let out_all =
        common::run_todo(&home, &work, &["--json", "list", "--status", "all"], &[]).unwrap();
    assert!(out_all.status.success());
    let parsed_all: serde_json::Value = parse_json(&out_all.stdout);
    assert_eq!(parsed_all["data"]["count"], 6);

    let bad =
        common::run_todo(&home, &work, &["--json", "list", "--status", "bogus"], &[]).unwrap();
    assert_eq!(bad.status.code(), Some(1));
    let bad_json: serde_json::Value = parse_json(&bad.stdout);
    assert_eq!(bad_json["error"]["code"], "BAD_VALUE");
}

#[test]
fn list_attribute_and_where_filters_work() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_fixture_proj(&tmp, "clean_basic.md");

    // --priority
    let p0 = common::run_todo(&home, &work, &["--json", "list", "--priority", "p0"], &[]).unwrap();
    let p0_json: serde_json::Value = parse_json(&p0.stdout);
    assert_eq!(p0_json["data"]["count"], 1);
    assert_eq!(p0_json["data"]["tasks"][0]["id"], "T-001");

    // --section (ignores leading number `1.` and `2)`)
    let sec =
        common::run_todo(&home, &work, &["--json", "list", "--section", "later"], &[]).unwrap();
    let sec_json: serde_json::Value = parse_json(&sec.stdout);
    assert_eq!(sec_json["data"]["count"], 1);
    assert_eq!(sec_json["data"]["tasks"][0]["id"], "T-003");

    // --type
    let ty = common::run_todo(
        &home,
        &work,
        &["--json", "list", "--type", "MAINTENANCE"],
        &[],
    )
    .unwrap();
    let ty_json: serde_json::Value = parse_json(&ty.stdout);
    assert_eq!(ty_json["data"]["count"], 1);
    assert_eq!(ty_json["data"]["tasks"][0]["id"], "T-002");

    // --area
    let area = common::run_todo(
        &home,
        &work,
        &["--json", "list", "--area", "greenhouse"],
        &[],
    )
    .unwrap();
    let area_json: serde_json::Value = parse_json(&area.stdout);
    assert_eq!(area_json["data"]["count"], 1);
    assert_eq!(area_json["data"]["tasks"][0]["id"], "T-001");

    // --owner
    let owner = common::run_todo(
        &home,
        &work,
        &["--json", "list", "--owner", "GARDENER-BOT"],
        &[],
    )
    .unwrap();
    let owner_json: serde_json::Value = parse_json(&owner.stdout);
    assert_eq!(owner_json["data"]["count"], 1);
    assert_eq!(owner_json["data"]["tasks"][0]["id"], "T-001");

    // --owner none (nobody)
    let unowned =
        common::run_todo(&home, &work, &["--json", "list", "--owner", "none"], &[]).unwrap();
    let unowned_json: serde_json::Value = parse_json(&unowned.stdout);
    assert_eq!(unowned_json["data"]["count"], 3);

    // --where repeatable, unknown field, case-insensitive
    let where_out = common::run_todo(
        &home,
        &work,
        &[
            "--json",
            "list",
            "--where",
            "custom_tag=MORNING-SHIFT",
            "--where",
            "area=Greenhouse",
        ],
        &[],
    )
    .unwrap();
    let where_json: serde_json::Value = parse_json(&where_out.stdout);
    assert_eq!(where_json["data"]["count"], 1);
    assert_eq!(where_json["data"]["tasks"][0]["id"], "T-001");

    // invalid --where exits 2
    let bad_where = common::run_todo(
        &home,
        &work,
        &["--json", "list", "--where", "noequals"],
        &[],
    )
    .unwrap();
    assert_eq!(bad_where.status.code(), Some(2));
}

#[cfg(feature = "test-hooks")]
#[test]
fn list_mine_stale_and_ready_filters_work() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let work = tmp.path().join("work");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&work).unwrap();

    // T-001 claimed at 09:30+01:00; T-002 open depends on T-001; T-006 open question.
    // Add T-007 open ready task and T-008 open task depending on archived T-099.
    let mut text = fs::read_to_string("tests/fixtures/clean_basic.md").unwrap();
    // T-001 has a level here: `list --ready` lists only leveled tasks (R-LEVEL-1).
    text = text.replace(
        "- priority: P0 · type: chore",
        "- priority: P0 · difficulty: 2 · type: chore",
    );
    text.push_str(
        "\n### T-007 · Ready open task\n- status: open\n- owner: —\n- priority: P1 · difficulty: 2\n\
         \n### T-008 · Depends on archived task\n- status: open\n- owner: —\n- difficulty: 2\n- depends: T-099\n",
    );
    fs::write(work.join("TODO.md"), text).unwrap();
    fs::write(
        work.join("TODO-archive.md"),
        "<!-- TEST FIXTURE: invented data, not a real task list -->\n## Archive\n\n\
         ### T-099 · Archived prerequisite\n- status: done\n- owner: helper-1\n",
    )
    .unwrap();

    // --mine requires agent
    let no_agent = common::run_todo(&home, &work, &["--json", "list", "--mine"], &[]).unwrap();
    assert_eq!(no_agent.status.code(), Some(2));

    let mine = common::run_todo(
        &home,
        &work,
        &["--json", "list", "--mine", "--agent", "gardener-bot"],
        &[("TODO_TEST_NOW", "2026-11-15T15:00:00+01:00")],
    )
    .unwrap();
    assert!(mine.status.success());
    let mine_json: serde_json::Value = parse_json(&mine.stdout);
    assert_eq!(mine_json["data"]["count"], 1);
    assert_eq!(mine_json["data"]["tasks"][0]["id"], "T-001");

    // At 15:00 same day, T-001 is NOT stale; ready tasks are T-007 and T-008.
    let ready_fresh = common::run_todo(
        &home,
        &work,
        &["--json", "list", "--ready"],
        &[("TODO_TEST_NOW", "2026-11-15T15:00:00+01:00")],
    )
    .unwrap();
    let ready_json: serde_json::Value = parse_json(&ready_fresh.stdout);
    let ready_ids: Vec<&str> = ready_json["data"]["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    assert_eq!(ready_ids, vec!["T-007", "T-008"]);

    let stale_fresh = common::run_todo(
        &home,
        &work,
        &["--json", "list", "--stale"],
        &[("TODO_TEST_NOW", "2026-11-15T15:00:00+01:00")],
    )
    .unwrap();
    let stale_fresh_json: serde_json::Value = parse_json(&stale_fresh.stdout);
    assert_eq!(stale_fresh_json["data"]["count"], 0);

    // After 25 hours, T-001 IS stale and therefore also appears in --ready.
    let stale_old = common::run_todo(
        &home,
        &work,
        &["--json", "list", "--stale"],
        &[("TODO_TEST_NOW", "2026-11-16T10:31:00+01:00")],
    )
    .unwrap();
    let stale_old_json: serde_json::Value = parse_json(&stale_old.stdout);
    assert_eq!(stale_old_json["data"]["count"], 1);
    assert_eq!(stale_old_json["data"]["tasks"][0]["id"], "T-001");

    let ready_old = common::run_todo(
        &home,
        &work,
        &["--json", "list", "--ready"],
        &[("TODO_TEST_NOW", "2026-11-16T10:31:00+01:00")],
    )
    .unwrap();
    let ready_old_json: serde_json::Value = parse_json(&ready_old.stdout);
    let ready_old_ids: Vec<&str> = ready_old_json["data"]["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    assert_eq!(ready_old_ids, vec!["T-001", "T-007", "T-008"]);
}

#[test]
fn list_archive_reads_archive_when_present_and_empty_when_absent() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_fixture_proj(&tmp, "clean_basic.md");

    let absent = common::run_todo(&home, &work, &["--json", "list", "--archive"], &[]).unwrap();
    assert!(absent.status.success());
    let absent_json: serde_json::Value = parse_json(&absent.stdout);
    assert_eq!(absent_json["data"]["archive"], true);
    assert_eq!(absent_json["data"]["count"], 0);

    fs::write(
        work.join("TODO-archive.md"),
        "<!-- TEST FIXTURE: invented data, not a real task list -->\n## Done\n\n\
         ### T-090 · Archived done task\n- status: done\n- owner: alice\n\
         ### T-091 · Archived dropped task\n- status: dropped\n- owner: —\n",
    )
    .unwrap();

    let present = common::run_todo(&home, &work, &["--json", "list", "--archive"], &[]).unwrap();
    assert!(present.status.success());
    let present_json: serde_json::Value = parse_json(&present.stdout);
    assert_eq!(present_json["data"]["archive"], true);
    assert_eq!(present_json["data"]["count"], 2);
}

#[test]
fn list_shortens_titles_unless_wide_and_warns_on_unsafe_files() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let work = tmp.path().join("work");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&work).unwrap();

    fs::write(
        work.join("TODO.md"),
        "<!-- TEST FIXTURE: invented data, not a real task list -->\n\
         ## Tasks\n\n\
         ### T-001 · A very long title that should definitely be truncated when terminal width is narrow\n\
         - status: open\n\n\
         <<<<<<< HEAD\n",
    )
    .unwrap();

    let narrow = common::run_todo(&home, &work, &["list"], &[("COLUMNS", "50")]).unwrap();
    assert!(narrow.status.success());
    let narrow_out = stdout_text(&narrow);
    let narrow_err = stderr_text(&narrow);
    assert!(narrow_err.contains("warning: TODO.md:"));
    let first_line = narrow_out.lines().next().unwrap();
    assert!(first_line.chars().count() <= 50, "line: {first_line}");
    assert!(first_line.ends_with('…'), "line: {first_line}");

    let wide = common::run_todo(&home, &work, &["list", "--wide"], &[("COLUMNS", "50")]).unwrap();
    assert!(wide.status.success());
    let wide_out = stdout_text(&wide);
    assert!(wide_out.contains("when terminal width is narrow"));
}

#[cfg(feature = "test-hooks")]
#[test]
fn list_json_matches_snapshot() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_fixture_proj(&tmp, "clean_basic.md");

    let out = common::run_todo(
        &home,
        &work,
        &["--json", "list"],
        &[("TODO_TEST_NOW", "2026-11-15T15:00:00+01:00")],
    )
    .unwrap();
    assert!(out.status.success());
    let parsed: serde_json::Value = parse_json(&out.stdout);
    insta::assert_json_snapshot!("cmd_list_json", parsed);
}

#[test]
fn list_json_fields_adds_the_asked_fields_as_values() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _) = setup_fixture_proj(&tmp, "clean_basic.md");

    let out = common::run_todo(
        &home,
        &work,
        &[
            "--json",
            "list",
            "--status",
            "all",
            "--fields",
            "commit, Verify,nope",
        ],
        &[],
    )
    .unwrap();
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let parsed = parse_json(&out.stdout);
    let rows = parsed["data"]["tasks"].as_array().unwrap();
    let with_commit: Vec<&serde_json::Value> = rows
        .iter()
        .filter(|row| row["values"]["commit"] == "abc1234, def5678")
        .collect();
    assert_eq!(with_commit.len(), 1, "{parsed}");
    for row in rows {
        let values = row["values"].as_object().unwrap();
        assert_eq!(values.len(), 3, "{row}");
        assert!(values["nope"].is_null(), "{row}");
        assert!(values.contains_key("verify"), "{row}");
    }

    // Without `--fields` the key is absent, and the text output does not change.
    let out = common::run_todo(&home, &work, &["--json", "list"], &[]).unwrap();
    let parsed = parse_json(&out.stdout);
    assert!(
        parsed["data"]["tasks"][0].get("values").is_none(),
        "{parsed}"
    );
}
