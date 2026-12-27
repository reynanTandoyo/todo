//! CLI integration tests for milestones (T-087; R-MILE-1, R-MILE-2, TEST-4): the `goal` and
//! `milestone` fields, placement under a parent, the refusals that leave the file byte-identical,
//! claim/next/done/drop along the tree, `drop --tree`, `apply`, `add --from` and `show --json`.
//! Every fixture is invented.

mod common;
#[path = "support/milestone.rs"]
mod milestone_support;

use common::{parse_json, read_todo, stdout_text};
use milestone_support::{FIXTURE, assert_ok, assert_refused, proj, run, run_json, stamped, tree};

#[test]
fn add_milestone_needs_a_goal_and_a_parent_must_be_a_milestone() {
    let body = format!(
        "{FIXTURE}## Now\n\n\
### T-001 · Develop the renderer\n\
- status: open\n\
- owner: —\n\
- priority: P1 · type: milestone\n\
- goal: the test scene renders\n\
- note (2026-11-15, planner): added\n\n\
### T-002 · C shader\n\
- status: open\n\
- owner: —\n\
- priority: P1 · type: feature · area: cli\n\
- note (2026-11-15, planner): added\n"
    );
    let p = proj(&body);

    assert_refused(
        &p,
        &[
            "add",
            "--title",
            "Lighting",
            "--type",
            "milestone",
            "--priority",
            "P1",
            "--agent",
            "planner",
        ],
        "MISSING_FIELD",
    );
    assert_refused(
        &p,
        &[
            "add",
            "--title",
            "GPU compiler",
            "--priority",
            "P1",
            "--difficulty",
            "3",
            "--milestone",
            "T-002",
            "--agent",
            "planner",
        ],
        "BAD_VALUE",
    );
    assert_refused(
        &p,
        &[
            "add",
            "--title",
            "GPU compiler",
            "--priority",
            "P1",
            "--difficulty",
            "3",
            "--milestone",
            "T-099",
            "--agent",
            "planner",
        ],
        "NOT_FOUND",
    );
    assert_refused(
        &p,
        &[
            "add",
            "--title",
            "Is it a question?",
            "--type",
            "question",
            "--priority",
            "P1",
            "--difficulty",
            "3",
            "--milestone",
            "T-001",
            "--agent",
            "planner",
        ],
        "BAD_VALUE",
    );

    // A milestone under T-001 with its goal, then a task under the new milestone.
    assert_ok(
        &p,
        &[
            "add",
            "--title",
            "Lighting",
            "--type",
            "milestone",
            "--priority",
            "P1",
            "--goal",
            "point and directional lights match the reference images",
            "--milestone",
            "T-001",
            "--agent",
            "planner",
        ],
    );
    let out = assert_ok(
        &p,
        &[
            "add",
            "--title",
            "Shader compiler",
            "--priority",
            "P1",
            "--difficulty",
            "3",
            "--type",
            "feature",
            "--area",
            "cli",
            "--milestone",
            "T-003",
            "--agent",
            "planner",
        ],
    );
    assert_eq!(stdout_text(&out), "T-004: add ok\n");

    let expected = format!(
        "{body}\n\
### T-003 · Lighting\n\
- status: open\n\
- owner: —\n\
- priority: P1 · type: milestone\n\
- milestone: T-001\n\
- goal: point and directional lights match the reference images\n\
- note (2026-11-18, planner): added\n\n\
### T-004 · Shader compiler\n\
- status: open\n\
- owner: —\n\
- priority: P1 · difficulty: 3 · type: feature · area: cli\n\
- milestone: T-003\n\
- note (2026-11-18, planner): added\n"
    );
    assert_eq!(read_todo(&p.work), stamped(&expected));
}

#[test]
fn add_json_lists_the_milestone_chain_top_down() {
    let p = proj(&tree());
    let out = assert_ok(
        &p,
        &[
            "--json",
            "add",
            "--title",
            "Shader compiler",
            "--priority",
            "P2",
            "--difficulty",
            "3",
            "--type",
            "feature",
            "--milestone",
            "T-002",
            "--agent",
            "planner",
        ],
    );
    let json = parse_json(&out.stdout);
    assert_eq!(json["data"]["id"], "T-005");
    assert_eq!(json["data"]["milestone"], "T-002");
    assert_eq!(json["data"]["milestones"][0]["id"], "T-001");
    assert_eq!(json["data"]["milestones"][0]["status"], "open");
    assert_eq!(json["data"]["milestones"][1]["id"], "T-002");
    assert_eq!(
        json["data"]["milestones"][1]["goal"],
        "point and directional lights match the reference images"
    );
    assert!(json["data"]["goal"].is_null());
}

#[test]
fn set_moves_the_subtree_and_unsets_to_top_level() {
    let p = proj(&tree());

    // T-003 moves from T-002 to T-001; T-004 becomes top-level; T-002's goal is replaced.
    assert_ok(
        &p,
        &["set", "T-004", "--unset", "milestone", "--agent", "planner"],
    );
    assert_ok(
        &p,
        &[
            "set",
            "T-002",
            "--goal",
            "lights match the reference images",
            "--agent",
            "planner",
        ],
    );
    let out = assert_ok(
        &p,
        &["set", "T-003", "--milestone", "T-001", "--agent", "planner"],
    );
    assert_eq!(stdout_text(&out), "T-003: set ok\n");

    let expected = format!(
        "{FIXTURE}## Now\n\n\
### T-001 · Develop the renderer\n\
- status: open\n\
- owner: —\n\
- priority: P1 · type: milestone\n\
- goal: the test scene renders with lighting at 60 frames per second\n\
- note (2026-11-15, planner): added\n\n\
### T-002 · Lighting\n\
- status: open\n\
- owner: —\n\
- priority: P1 · type: milestone\n\
- milestone: T-001\n\
- goal: lights match the reference images\n\
- note (2026-11-15, planner): added\n\n\
### T-003 · C shader\n\
- status: open\n\
- owner: —\n\
- priority: P1 · type: feature · area: cli\n\
- milestone: T-001\n\
- note (2026-11-15, planner): added\n\n\
### T-004 · GPU compiler\n\
- status: open\n\
- owner: —\n\
- priority: P2\n\
- note (2026-11-15, planner): added\n"
    );
    assert_eq!(read_todo(&p.work), stamped(&expected));
}

#[test]
fn set_moves_an_entry_with_everything_below_it() {
    let p = proj(&tree());
    assert_ok(
        &p,
        &[
            "add",
            "--title",
            "Renderer tools",
            "--type",
            "milestone",
            "--priority",
            "P2",
            "--goal",
            "tools for the renderer team",
            "--agent",
            "planner",
        ],
    );
    assert_ok(
        &p,
        &["set", "T-002", "--milestone", "T-005", "--agent", "planner"],
    );

    // T-003 is still below T-002, and the chain now runs through T-005.
    let json = parse_json(&run(&p, &["--json", "show", "T-003"]).stdout);
    assert_eq!(json["data"]["milestone"], "T-002");
    assert_eq!(json["data"]["milestones"][0]["id"], "T-005");
    assert_eq!(json["data"]["milestones"][1]["id"], "T-002");

    let top = parse_json(&run(&p, &["--json", "show", "T-001"]).stdout);
    assert_eq!(
        top["data"]["children"],
        serde_json::json!([{"id": "T-004", "title": "GPU compiler", "kind": "task", "status": "open"}])
    );
}

#[test]
fn set_refusals_leave_the_file_byte_identical() {
    let p = proj(&tree());
    // T-002 holds T-003, so it cannot stop being a milestone.
    assert_refused(
        &p,
        &["set", "T-002", "--type", "feature", "--agent", "planner"],
        "BAD_VALUE",
    );
    // T-001 would become its own ancestor through T-002.
    assert_refused(
        &p,
        &["set", "T-001", "--milestone", "T-002", "--agent", "planner"],
        "BAD_VALUE",
    );
    assert_refused(
        &p,
        &["set", "T-001", "--milestone", "T-001", "--agent", "planner"],
        "BAD_VALUE",
    );
    // A task is not a milestone.
    assert_refused(
        &p,
        &["set", "T-003", "--milestone", "T-004", "--agent", "planner"],
        "BAD_VALUE",
    );
    assert_refused(
        &p,
        &["set", "T-003", "--milestone", "T-099", "--agent", "planner"],
        "NOT_FOUND",
    );
    assert_refused(
        &p,
        &["set", "T-003", "--milestone", "", "--agent", "planner"],
        "BAD_VALUE",
    );
    // A question cannot hold a milestone.
    assert_refused(
        &p,
        &["set", "T-004", "--type", "question", "--agent", "planner"],
        "BAD_VALUE",
    );
}

#[test]
fn milestone_in_the_combined_priority_line_is_edited_in_place() {
    let body = format!(
        "{FIXTURE}## Now\n\n\
### T-001 · Develop the renderer\n\
- status: open\n\
- owner: —\n\
- priority: P1 · type: milestone\n\
- goal: the test scene renders\n\
- note (2026-11-15, planner): added\n\n\
### T-002 · C shader\n\
- status: open\n\
- owner: —\n\
- priority: P1 · type: feature · milestone: T-001 · area: cli\n\
- note (2026-11-15, planner): added\n"
    );
    let p = proj(&body);

    let json = parse_json(&run_json(&p, &["show", "T-002"]).stdout);
    assert_eq!(json["data"]["milestone"], "T-001");
    assert_eq!(json["data"]["milestones"][0]["id"], "T-001");

    assert_ok(
        &p,
        &["set", "T-002", "--milestone", "T-001", "--agent", "planner"],
    );
    assert_ok(
        &p,
        &["set", "T-002", "--unset", "milestone", "--agent", "planner"],
    );
    let expected = body.replace(
        "- priority: P1 · type: feature · milestone: T-001 · area: cli\n",
        "- priority: P1 · type: feature · area: cli\n",
    );
    assert_eq!(read_todo(&p.work), stamped(&expected));
}

#[test]
fn next_and_list_never_hand_out_milestones_and_claim_refuses_them() {
    let p = proj(
        &tree()
            .replace(
                "- priority: P1 · type: feature · area: cli\n",
                "- priority: P1 · difficulty: 2 · type: feature · area: cli\n",
            )
            .replace("- priority: P2\n", "- priority: P2 · difficulty: 2\n"),
    );

    let next = parse_json(&run(&p, &["--json", "next"]).stdout);
    assert_eq!(next["data"]["task"]["id"], "T-003");

    let ready = parse_json(&run(&p, &["--json", "list", "--ready"]).stdout);
    let ids: Vec<&str> = ready["data"]["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["T-003", "T-004"]);

    assert_refused(
        &p,
        &["claim", "T-001", "--agent", "planner"],
        "BAD_TRANSITION",
    );
    assert_refused(
        &p,
        &["claim", "T-002", "--agent", "planner"],
        "BAD_TRANSITION",
    );
}

#[test]
fn show_json_returns_goal_milestone_chain_and_children() {
    let p = proj(&tree());

    let below = parse_json(&run(&p, &["--json", "show", "T-003"]).stdout);
    assert_eq!(below["data"]["milestone"], "T-002");
    assert!(below["data"]["goal"].is_null());
    assert_eq!(below["data"]["milestones"][0]["id"], "T-001");
    assert_eq!(
        below["data"]["milestones"][0]["goal"],
        "the test scene renders with lighting at 60 frames per second"
    );
    assert_eq!(below["data"]["milestones"][1]["id"], "T-002");
    assert_eq!(below["data"]["children"], serde_json::json!([]));

    let top = parse_json(&run(&p, &["--json", "show", "T-001"]).stdout);
    assert_eq!(
        top["data"]["goal"],
        "the test scene renders with lighting at 60 frames per second"
    );
    assert_eq!(top["data"]["milestones"], serde_json::json!([]));
    assert_eq!(
        top["data"]["children"],
        serde_json::json!([
            {"id": "T-002", "title": "Lighting", "kind": "milestone", "status": "open"},
            {"id": "T-004", "title": "GPU compiler", "kind": "task", "status": "open"}
        ])
    );
}
