//! CLI tests for what `todo split` refuses, and that a refused split changes nothing.

mod common;
#[path = "support/split.rs"]
mod split_support;

use common::{parse_json, read_todo};
use split_support::{
    CHILDREN, TO_SPLIT, assert_ok, assert_refused, next_add_id_text, proj, write_file,
};

#[test]
fn split_refuses_a_done_dropped_milestone_question_or_idea_and_changes_nothing() {
    let body = "### T-001 · Finished\n- status: done\n- owner: planner\n- priority: P1 · difficulty: 2\n- note (2026-11-15, planner): added\n\n\
### T-002 · Abandoned\n- status: dropped\n- owner: —\n- priority: P1 · difficulty: 2\n- note (2026-11-15, planner): added\n\n\
### T-003 · Renderer\n- status: open\n- owner: —\n- priority: P1 · type: milestone\n- goal: the renderer draws scenes\n- note (2026-11-15, planner): added\n\n\
### T-004 · Should shadows be soft?\n- status: open\n- owner: —\n- type: question\n- note (2026-11-15, planner): added\n\n\
### T-005 · Cloud shaders\n- status: open\n- owner: —\n- type: idea\n- note (2026-11-15, planner): added\n";
    let p = proj(body);
    let children = write_file(&p, "children.jsonl", CHILDREN);
    let args = |id: &str| {
        vec![
            "split".to_string(),
            id.to_string(),
            "--from".to_string(),
            children.clone(),
            "--goal".to_string(),
            "g".to_string(),
            "--agent".to_string(),
            "planner".to_string(),
        ]
    };
    for (id, code) in [
        ("T-001", "BAD_TRANSITION"),
        ("T-002", "BAD_TRANSITION"),
        ("T-003", "BAD_VALUE"),
        ("T-004", "BAD_VALUE"),
        ("T-005", "BAD_VALUE"),
    ] {
        let owned = args(id);
        let refs: Vec<&str> = owned.iter().map(String::as_str).collect();
        assert_refused(&p, &refs, code);
    }
}

#[test]
fn split_refuses_a_task_claimed_by_another_agent_unless_forced() {
    let body = TO_SPLIT.replacen(
        "- status: open\n- owner: —\n",
        "- status: claimed\n- owner: alice\n- claimed: 2026-11-15T09:00+01:00\n",
        1,
    );
    let p = proj(&body);
    let children = write_file(&p, "children.jsonl", CHILDREN);

    assert_refused(
        &p,
        &[
            "split",
            "T-001",
            "--from",
            children.as_str(),
            "--agent",
            "bob",
        ],
        "NOT_OWNER",
    );

    assert_ok(
        &p,
        &[
            "split",
            "T-001",
            "--from",
            children.as_str(),
            "--agent",
            "bob",
            "--force",
        ],
    );
    let text = read_todo(&p.work);
    let block = text.split("### T-003").next().unwrap();
    assert!(
        block.contains("- note (2026-11-18, bob): forced split (owner was alice)\n- note (2026-11-18, bob): split into T-003, T-004\n"),
        "{block}"
    );
    assert!(block.contains("- status: open\n- owner: —\n"), "{block}");
    assert!(!block.contains("claimed:"), "{block}");
}

#[test]
fn split_refuses_a_child_that_names_a_milestone_a_section_or_no_level_and_changes_nothing() {
    let p = proj(TO_SPLIT);
    // (children, error code, the start of the message)
    let cases = [
        (
            r#"{"title":"Draw the floor","priority":"P1","difficulty":"2"}
{"title":"Light the cube","priority":"P2","difficulty":"3","milestone":"T-002"}"#,
            "BAD_VALUE",
            "--from line 2: a child names no milestone",
        ),
        (
            r#"{"title":"Draw the floor","priority":"P1","difficulty":"2","section":"Now"}"#,
            "BAD_VALUE",
            "--from line 1: a child takes the section",
        ),
        (
            r#"{"title":"Should it shine?","type":"question"}"#,
            "BAD_VALUE",
            "--from line 1: a question is not part of the milestone tree",
        ),
        (
            r#"{"title":"No level","priority":"P1"}"#,
            "MISSING_FIELD",
            "missing required field `difficulty`",
        ),
    ];
    for (index, (lines, code, message)) in cases.iter().enumerate() {
        let children = write_file(&p, &format!("bad-{index}.jsonl"), lines);
        let out = assert_refused(
            &p,
            &[
                "split",
                "T-001",
                "--from",
                children.as_str(),
                "--goal",
                "g",
                "--agent",
                "planner",
            ],
            code,
        );
        let text = parse_json(&out.stdout)["error"]["message"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(text.starts_with(message), "{text}");
    }
}

#[test]
fn split_is_all_or_nothing_and_leaves_the_ids_alone() {
    let p = proj(TO_SPLIT);
    // The second child names a dependency that does not exist: nothing is written, and the next
    // task still gets T-003.
    let bad_ref = write_file(
        &p,
        "dangling.jsonl",
        "{\"title\":\"Draw the floor\",\"priority\":\"P1\",\"difficulty\":\"2\",\"ref\":\"floor\"}\n\
         {\"title\":\"Light the cube\",\"priority\":\"P2\",\"difficulty\":\"3\",\"depends\":\"@nope\"}\n",
    );
    assert_refused(
        &p,
        &[
            "split",
            "T-001",
            "--from",
            bad_ref.as_str(),
            "--goal",
            "g",
            "--agent",
            "planner",
        ],
        "BAD_VALUE",
    );

    // A child whose title another active task has is refused the same way.
    let clash = write_file(
        &p,
        "clash.jsonl",
        "{\"title\":\"Lighting\",\"priority\":\"P1\",\"difficulty\":\"2\"}\n",
    );
    assert_refused(
        &p,
        &[
            "split",
            "T-001",
            "--from",
            clash.as_str(),
            "--goal",
            "g",
            "--agent",
            "planner",
        ],
        "DUPLICATE_TITLE",
    );

    assert_eq!(next_add_id_text(&p), "T-003");
}

#[test]
fn split_by_any_agent_when_the_task_has_no_owner() {
    let p = proj(TO_SPLIT);
    let children = write_file(&p, "children.jsonl", CHILDREN);
    assert_ok(
        &p,
        &[
            "split",
            "T-001",
            "--from",
            children.as_str(),
            "--agent",
            "carol",
        ],
    );
    assert!(read_todo(&p.work).contains("- note (2026-11-18, carol): split into T-003, T-004\n"));
}
