//! CLI integration tests for `todo waves`: the waves, lanes, longest chain, workers at once, the
//! entries apart, the markers of level and detail, the milestone view and the JSON shape (T-163;
//! R-WAVE-1, R-DEP-1, R-MILE-6, R-SCOPE-1, R-DETAIL-2, R-READ-4, TEST-4).

mod common;
#[path = "support/waves.rs"]
mod waves_support;

use common::{parse_json, read_todo, run_todo, stderr_text, stdout_text};
use serde_json::Value;
use std::fs;
use std::path::Path;
use std::process::Output;
use tempfile::TempDir;
use waves_support::{EVERYTHING, doc, project, task, wave_of, waves_json};

/// Runs `todo waves` with `args` in `work` and returns the output.
fn waves(home: &Path, work: &Path, args: &[&str]) -> Output {
    let mut all = vec!["waves"];
    all.extend_from_slice(args);
    run_todo(home, work, &all, &[]).expect("run todo waves")
}

/// The IDs of one lane, in order, as the JSON gives them.
fn lane_ids(lane: &Value) -> Vec<String> {
    lane.as_array()
        .expect("lane is an array")
        .iter()
        .map(|t| t["id"].as_str().expect("id").to_string())
        .collect()
}

/// The lanes of wave `number` as lists of IDs.
fn lanes_of_wave(json: &Value, number: u64) -> Vec<Vec<String>> {
    let wave = json["data"]["waves"]
        .as_array()
        .expect("waves")
        .iter()
        .find(|w| w["wave"] == number)
        .unwrap_or_else(|| panic!("no wave {number}"));
    wave["lanes"]
        .as_array()
        .expect("lanes")
        .iter()
        .map(lane_ids)
        .collect()
}

#[test]
fn waves_json_matches_snapshot() {
    let tmp = TempDir::new().expect("tempdir");
    let (home, work) = project(&tmp, EVERYTHING);
    let json = waves_json(&home, &work, &[]);
    insta::assert_json_snapshot!("waves_json", json);
}

#[test]
fn waves_json_has_the_schema_and_the_counts_of_the_fixture() {
    let tmp = TempDir::new().expect("tempdir");
    let (home, work) = project(&tmp, EVERYTHING);
    let json = waves_json(&home, &work, &[]);
    assert_eq!(json["schema"], "todo.waves.v1");
    // Fifteen unfinished tasks: seven placed, eight apart. The milestones, the question and the
    // finished task are not counted.
    assert_eq!(json["data"]["tasks"], 15);
    assert_eq!(json["data"]["wave_count"], 2);
    assert_eq!(json["data"]["max_workers"], 3);
    assert!(json["data"]["milestone"].is_null());
}

#[test]
fn text_output_shows_the_waves_lanes_chain_and_the_apart_tasks() {
    let tmp = TempDir::new().expect("tempdir");
    let (home, work) = project(&tmp, EVERYTHING);
    let out = waves(&home, &work, &[]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let text = stdout_text(&out);
    assert!(
        text.contains("up to 3 workers at once"),
        "header missing:\n{text}"
    );
    assert!(text.contains("wave 1: 3 tasks in 3 lanes"), "{text}");
    assert!(
        text.contains("  lane 1: T-001 Parse the config file [claimed by alice]"),
        "{text}"
    );
    // T-002 and T-003 share src/loader.rs, so they share a lane and run one after the other.
    assert!(
        text.contains("  lane 1: T-002 Write the loader then T-003 Document the keys"),
        "{text}"
    );
    assert!(text.contains("T-004 Render the report [not ready: files: folder or pattern]"));
    assert!(
        text.contains(
            "  T-005 Pick a colour theme: no level: give it one with todo set T-005 --difficulty <level>"
        ),
        "{text}"
    );
    assert!(
        text.contains("longest chain, 2 tasks: T-001 -> T-002"),
        "{text}"
    );
    assert!(text.contains("not in a wave (9):"), "{text}");
    assert!(
        text.contains("  T-006 Wait for the API key: blocked: waiting for the API key"),
        "{text}"
    );
    assert!(
        text.contains("  T-007 Write the schema: given back: the schema file does not exist"),
        "{text}"
    );
}

#[test]
fn wave_one_is_what_is_ready_now_and_a_task_waits_for_the_tasks_it_depends_on() {
    let tmp = TempDir::new().expect("tempdir");
    let (home, work) = project(&tmp, EVERYTHING);
    let json = waves_json(&home, &work, &[]);
    assert_eq!(
        wave_of(&json, "T-001"),
        Some(1),
        "claimed tasks are running in wave 1"
    );
    assert_eq!(wave_of(&json, "T-002"), Some(2));
    assert_eq!(wave_of(&json, "T-003"), Some(2));
    assert_eq!(
        wave_of(&json, "T-014"),
        Some(1),
        "a finished dependency does not wait"
    );
    assert_eq!(
        wave_of(&json, "T-021"),
        Some(2),
        "the milestone's dependency is inherited"
    );
}

#[test]
fn tasks_that_share_files_form_one_lane_even_through_another_task() {
    let tmp = TempDir::new().expect("tempdir");
    let body = [
        task(
            "T-001",
            "Alpha",
            "- status: open\n- priority: P1\n- difficulty: 3\n- files: src/x.rs, src/y.rs\n",
        ),
        task(
            "T-002",
            "Beta",
            "- status: open\n- priority: P1\n- difficulty: 3\n- files: src/y.rs, src/z.rs\n",
        ),
        task(
            "T-003",
            "Gamma",
            "- status: open\n- priority: P1\n- difficulty: 3\n- files: src/z.rs\n",
        ),
        task(
            "T-004",
            "Delta, no files",
            "- status: open\n- priority: P1\n- difficulty: 3\n",
        ),
        task(
            "T-005",
            "Epsilon",
            "- status: open\n- priority: P1\n- difficulty: 3\n- files: src/w.rs\n",
        ),
    ]
    .concat();
    let (home, work) = project(&tmp, &body);
    let json = waves_json(&home, &work, &[]);
    assert_eq!(
        lanes_of_wave(&json, 1),
        vec![
            vec!["T-001", "T-002", "T-003"],
            vec!["T-004"],
            vec!["T-005"],
        ]
    );
    assert_eq!(json["data"]["max_workers"], 3);
    assert_eq!(json["data"]["waves"][0]["size"]["tasks"], 5);
    assert_eq!(json["data"]["waves"][0]["size"]["lanes"], 3);
}

#[test]
fn the_longest_chain_gives_the_number_of_waves_task_by_task() {
    let tmp = TempDir::new().expect("tempdir");
    let body = format!(
        "{}{}{}",
        task(
            "T-001",
            "First",
            "- status: open\n- priority: P1\n- difficulty: 3\n"
        ),
        task(
            "T-002",
            "Second",
            "- status: open\n- priority: P1\n- difficulty: 3\n- depends: T-001\n"
        ),
        task(
            "T-003",
            "Third",
            "- status: open\n- priority: P1\n- difficulty: 3\n- depends: T-002\n"
        ),
    );
    let (home, work) = project(&tmp, &body);
    let json = waves_json(&home, &work, &[]);
    assert_eq!(json["data"]["wave_count"], 3);
    assert_eq!(json["data"]["max_workers"], 1);
    let chain: Vec<&str> = json["data"]["longest_chain"]
        .as_array()
        .expect("chain")
        .iter()
        .map(|t| t["id"].as_str().expect("id"))
        .collect();
    assert_eq!(chain, vec!["T-001", "T-002", "T-003"]);
}

#[test]
fn a_dependency_on_a_milestone_waits_for_the_entries_below_it() {
    let tmp = TempDir::new().expect("tempdir");
    let body = format!(
        "{}{}{}{}",
        task(
            "T-100",
            "The milestone",
            "- type: milestone\n- status: open\n- priority: P1\n- goal: the thing\n"
        ),
        task(
            "T-101",
            "Child one",
            "- status: open\n- priority: P1\n- difficulty: 3\n- milestone: T-100\n"
        ),
        task(
            "T-102",
            "Child two",
            "- status: open\n- priority: P1\n- difficulty: 3\n- milestone: T-100\n- depends: T-101\n"
        ),
        task(
            "T-103",
            "Waits for the milestone",
            "- status: open\n- priority: P1\n- difficulty: 3\n- depends: T-100\n"
        ),
    );
    let (home, work) = project(&tmp, &body);
    let json = waves_json(&home, &work, &[]);
    assert_eq!(wave_of(&json, "T-101"), Some(1));
    assert_eq!(wave_of(&json, "T-102"), Some(2));
    assert_eq!(
        wave_of(&json, "T-103"),
        Some(3),
        "the milestone is finished only after the entries below it"
    );
}

#[test]
fn a_milestone_dependency_is_inherited_by_the_tasks_below_it() {
    let tmp = TempDir::new().expect("tempdir");
    let body = format!(
        "{}{}{}",
        task(
            "T-001",
            "Prerequisite",
            "- status: open\n- priority: P1\n- difficulty: 3\n"
        ),
        task(
            "T-100",
            "The milestone",
            "- type: milestone\n- status: open\n- priority: P1\n- goal: the thing\n- depends: T-001\n"
        ),
        task(
            "T-101",
            "Child",
            "- status: open\n- priority: P1\n- difficulty: 3\n- milestone: T-100\n"
        ),
    );
    let (home, work) = project(&tmp, &body);
    let json = waves_json(&home, &work, &[]);
    assert_eq!(wave_of(&json, "T-001"), Some(1));
    assert_eq!(wave_of(&json, "T-101"), Some(2));
}

#[test]
fn finished_dropped_and_archived_dependencies_do_not_make_a_task_wait() {
    let tmp = TempDir::new().expect("tempdir");
    let body = format!(
        "{}{}{}",
        task(
            "T-001",
            "Done before",
            "- status: done\n- priority: P1\n- difficulty: 3\n"
        ),
        task(
            "T-002",
            "Dropped before",
            "- status: dropped\n- priority: P1\n- difficulty: 3\n"
        ),
        task(
            "T-003",
            "Depends on all three",
            "- status: open\n- priority: P1\n- difficulty: 3\n- depends: T-001, T-002, T-900\n"
        ),
    );
    let (home, work) = project(&tmp, &body);
    // T-900 is archived and done, so it does not hold T-003 back either.
    fs::write(
        work.join("TODO-archive.md"),
        doc(&task(
            "T-900",
            "Archived",
            "- status: done\n- priority: P1\n- difficulty: 3\n",
        )),
    )
    .expect("write archive");
    let json = waves_json(&home, &work, &[]);
    assert_eq!(wave_of(&json, "T-003"), Some(1));
    assert_eq!(json["data"]["wave_count"], 1);
}

#[test]
fn the_milestone_view_shows_its_tasks_with_the_wave_numbers_of_the_whole_file() {
    let tmp = TempDir::new().expect("tempdir");
    let (home, work) = project(&tmp, EVERYTHING);
    let json = waves_json(&home, &work, &["T-020"]);
    assert_eq!(json["data"]["milestone"], "T-020");
    // Only T-021 is below T-020; it waits for T-001 through the milestone, so it is in wave 2.
    assert_eq!(json["data"]["tasks"], 1);
    assert_eq!(wave_of(&json, "T-021"), Some(2));
    assert_eq!(wave_of(&json, "T-001"), None, "not below the milestone");
    assert_eq!(json["data"]["wave_count"], 2);
    let chain: Vec<&str> = json["data"]["longest_chain"]
        .as_array()
        .expect("chain")
        .iter()
        .map(|t| t["id"].as_str().expect("id"))
        .collect();
    assert_eq!(
        chain,
        vec!["T-001", "T-021"],
        "the chain that ends in the milestone's task"
    );
}

#[test]
fn the_milestone_argument_must_be_a_milestone_or_exist() {
    let tmp = TempDir::new().expect("tempdir");
    let (home, work) = project(&tmp, EVERYTHING);
    let not_a_milestone = waves(&home, &work, &["T-001", "--json"]);
    assert_eq!(not_a_milestone.status.code(), Some(1));
    let json = parse_json(&not_a_milestone.stdout);
    assert_eq!(json["error"]["code"], "BAD_VALUE");

    let missing = waves(&home, &work, &["T-999", "--json"]);
    assert_eq!(missing.status.code(), Some(1));
    let json = parse_json(&missing.stdout);
    assert_eq!(json["error"]["code"], "NOT_FOUND");
}

#[test]
fn a_file_without_unfinished_tasks_has_no_waves() {
    let tmp = TempDir::new().expect("tempdir");
    let body = task(
        "T-001",
        "Finished",
        "- status: done\n- priority: P1\n- difficulty: 1\n",
    );
    let (home, work) = project(&tmp, &body);
    let out = waves(&home, &work, &[]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    assert!(stdout_text(&out).contains("no unfinished task"));
    let json = waves_json(&home, &work, &[]);
    assert_eq!(json["data"]["tasks"], 0);
    assert_eq!(json["data"]["wave_count"], 0);
    assert_eq!(json["data"]["max_workers"], 0);
    assert_eq!(json["data"]["waves"], serde_json::json!([]));
    assert_eq!(json["data"]["longest_chain"], serde_json::json!([]));
}

#[test]
fn waves_reads_only_and_leaves_todo_md_byte_identical() {
    let tmp = TempDir::new().expect("tempdir");
    let (home, work) = project(&tmp, EVERYTHING);
    let before = read_todo(&work);
    let out = waves(&home, &work, &[]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    assert_eq!(read_todo(&work), before);
}
