//! CLI tests for finishing milestones with `done` and `drop`, and for milestones in batches
//! (`add --from`, `apply`).

mod common;
#[path = "support/milestone.rs"]
mod milestone_support;

use common::{parse_json, read_todo, stdout_text};
use milestone_support::{FIXTURE, assert_ok, assert_refused, error_code, proj, run, stamped, tree};
use std::fs;

#[test]
fn done_and_drop_of_a_milestone_count_claimed_and_blocked_entries_below() {
    let p = proj(&tree());
    assert_ok(&p, &["claim", "T-003", "--agent", "bob"]);
    let refused = assert_refused(
        &p,
        &["done", "T-002", "--agent", "planner"],
        "BAD_TRANSITION",
    );
    assert_eq!(
        parse_json(&refused.stdout)["error"]["unfinished"],
        serde_json::json!(["T-003"])
    );

    assert_ok(
        &p,
        &[
            "block",
            "T-003",
            "--note",
            "waiting for the scene",
            "--agent",
            "bob",
        ],
    );
    assert_refused(
        &p,
        &["done", "T-002", "--agent", "planner"],
        "BAD_TRANSITION",
    );
    assert_refused(
        &p,
        &["drop", "T-002", "--note", "scope cut", "--agent", "planner"],
        "BAD_TRANSITION",
    );
}

#[test]
fn done_on_a_milestone_waits_for_the_entries_below_unless_forced() {
    let p = proj(&tree());

    let refused = assert_refused(
        &p,
        &["done", "T-002", "--agent", "planner"],
        "BAD_TRANSITION",
    );
    let unfinished = parse_json(&refused.stdout)["error"]["unfinished"].clone();
    assert_eq!(unfinished, serde_json::json!(["T-003"]));

    let out = assert_ok(
        &p,
        &[
            "done",
            "T-002",
            "--force",
            "--note",
            "lights checked",
            "--agent",
            "planner",
        ],
    );
    assert_eq!(stdout_text(&out), "T-002: done ok\n");

    let expected = format!(
        "{FIXTURE}## Now\n\n\
### T-001 · Develop the renderer\n\
- status: open\n\
- owner: —\n\
- priority: P1 · type: milestone\n\
- goal: the test scene renders with lighting at 60 frames per second\n\
- note (2026-11-15, planner): added\n\n\
### T-002 · Lighting\n\
- status: done\n\
- owner: planner\n\
- priority: P1 · type: milestone\n\
- milestone: T-001\n\
- goal: point and directional lights match the reference images\n\
- note (2026-11-15, planner): added\n\
- note (2026-11-18, planner): forced done (1 entries below unfinished)\n\
- note (2026-11-18, planner): done — lights checked\n\n\
### T-003 · C shader\n\
- status: open\n\
- owner: —\n\
- priority: P1 · type: feature · area: cli\n\
- milestone: T-002\n\
- note (2026-11-15, planner): added\n\n\
### T-004 · GPU compiler\n\
- status: open\n\
- owner: —\n\
- priority: P2\n\
- milestone: T-001\n\
- note (2026-11-15, planner): added\n"
    );
    assert_eq!(read_todo(&p.work), stamped(&expected));
}

#[test]
fn drop_of_a_milestone_names_drop_tree_and_drop_tree_drops_the_subtree() {
    let p = proj(&tree());

    assert_refused(
        &p,
        &["drop", "T-001", "--note", "scope cut", "--agent", "planner"],
        "BAD_TRANSITION",
    );
    assert_refused(
        &p,
        &[
            "drop",
            "T-003",
            "--tree",
            "--note",
            "scope cut",
            "--agent",
            "planner",
        ],
        "BAD_VALUE",
    );

    let out = assert_ok(
        &p,
        &[
            "drop",
            "T-001",
            "--tree",
            "--note",
            "scope cut",
            "--agent",
            "planner",
        ],
    );
    assert_eq!(
        stdout_text(&out),
        "T-001: drop ok\ndropped below T-001: T-002, T-003, T-004\n"
    );

    let expected = format!(
        "{FIXTURE}## Now\n\n\
### T-001 · Develop the renderer\n\
- status: dropped\n\
- owner: —\n\
- priority: P1 · type: milestone\n\
- goal: the test scene renders with lighting at 60 frames per second\n\
- note (2026-11-15, planner): added\n\
- note (2026-11-18, planner): dropped — scope cut\n\n\
### T-002 · Lighting\n\
- status: dropped\n\
- owner: —\n\
- priority: P1 · type: milestone\n\
- milestone: T-001\n\
- goal: point and directional lights match the reference images\n\
- note (2026-11-15, planner): added\n\
- note (2026-11-18, planner): dropped with T-001 — scope cut\n\n\
### T-003 · C shader\n\
- status: dropped\n\
- owner: —\n\
- priority: P1 · type: feature · area: cli\n\
- milestone: T-002\n\
- note (2026-11-15, planner): added\n\
- note (2026-11-18, planner): dropped with T-001 — scope cut\n\n\
### T-004 · GPU compiler\n\
- status: dropped\n\
- owner: —\n\
- priority: P2\n\
- milestone: T-001\n\
- note (2026-11-15, planner): added\n\
- note (2026-11-18, planner): dropped with T-001 — scope cut\n"
    );
    assert_eq!(read_todo(&p.work), stamped(&expected));
}

#[test]
fn drop_tree_refuses_another_agents_claim_unless_forced() {
    let p = proj(&tree());
    assert_ok(&p, &["claim", "T-003", "--agent", "bob"]);
    let before = read_todo(&p.work);

    assert_refused(
        &p,
        &[
            "drop",
            "T-001",
            "--tree",
            "--note",
            "scope cut",
            "--agent",
            "planner",
        ],
        "NOT_OWNER",
    );
    assert_eq!(read_todo(&p.work), before);

    assert_ok(
        &p,
        &[
            "drop",
            "T-001",
            "--tree",
            "--force",
            "--note",
            "scope cut",
            "--agent",
            "planner",
        ],
    );
    let after = read_todo(&p.work);
    assert!(after.contains("### T-003 · C shader\n- status: dropped\n- owner: bob\n"));
    assert!(after.contains("- note (2026-11-18, planner): forced drop (owner was bob)\n"));
    assert!(after.contains("- note (2026-11-18, planner): dropped with T-001 — scope cut\n"));
}

#[test]
fn add_from_accepts_milestone_references_and_refuses_bad_ones_whole() {
    let p = proj(&tree());
    let batch = p.work.join("batch.jsonl");

    fs::write(
        &batch,
        concat!(
            "{\"ref\":\"m\",\"title\":\"Shading\",\"type\":\"milestone\",\"priority\":\"P1\",",
            "\"goal\":\"surfaces shade correctly\",\"milestone\":\"T-001\"}\n",
            "{\"title\":\"Shading pass\",\"priority\":\"P2\",\"difficulty\":\"3\",\"milestone\":\"@m\"}\n",
            "{\"title\":\"Lighting pass\",\"priority\":\"P2\",\"difficulty\":\"3\",\"fields\":{\"milestone\":\"T-002\"}}\n",
        ),
    )
    .unwrap();
    let out = assert_ok(&p, &["add", "--from", "batch.jsonl", "--agent", "planner"]);
    assert_eq!(
        stdout_text(&out),
        "T-005: add ok\nT-006: add ok\nT-007: add ok\n"
    );

    let body = read_todo(&p.work);
    assert!(body.ends_with(concat!(
        "\n### T-005 · Shading\n",
        "- status: open\n",
        "- owner: —\n",
        "- priority: P1 · type: milestone\n",
        "- milestone: T-001\n",
        "- goal: surfaces shade correctly\n",
        "- note (2026-11-18, planner): added\n",
        "\n### T-006 · Shading pass\n",
        "- status: open\n",
        "- owner: —\n",
        "- priority: P2 · difficulty: 3\n",
        "- milestone: T-005\n",
        "- note (2026-11-18, planner): added\n",
        "\n### T-007 · Lighting pass\n",
        "- status: open\n",
        "- owner: —\n",
        "- priority: P2 · difficulty: 3\n",
        "- milestone: T-002\n",
        "- note (2026-11-18, planner): added\n",
    )));

    // Each batch below is refused as a whole, so nothing is written.
    fs::write(
        &batch,
        "{\"title\":\"Lost\",\"priority\":\"P2\",\"difficulty\":\"3\",\"milestone\":\"@nope\"}\n",
    )
    .unwrap();
    let out = run(
        &p,
        &[
            "--json",
            "add",
            "--from",
            "batch.jsonl",
            "--agent",
            "planner",
        ],
    );
    assert_eq!(error_code(&out), "BAD_VALUE");
    let before = read_todo(&p.work);

    for line in [
        "{\"title\":\"Lost\",\"priority\":\"P2\",\"difficulty\":\"3\",\"milestone\":\"T-004\"}\n",
        "{\"title\":\"Lost\",\"type\":\"milestone\",\"priority\":\"P2\"}\n",
        "{\"title\":\"Lost\",\"type\":\"question\",\"priority\":\"P2\",\"milestone\":\"T-001\"}\n",
        "{\"ref\":\"a\",\"title\":\"A\",\"type\":\"milestone\",\"goal\":\"g\",\"priority\":\"P1\",\"milestone\":\"@b\"}\n{\"ref\":\"b\",\"title\":\"B\",\"type\":\"milestone\",\"goal\":\"g\",\"priority\":\"P1\",\"milestone\":\"@a\"}\n",
    ] {
        fs::write(&batch, line).unwrap();
        let out = run(
            &p,
            &[
                "--json",
                "add",
                "--from",
                "batch.jsonl",
                "--agent",
                "planner",
            ],
        );
        assert_eq!(out.status.code(), Some(1), "exit code for {line:?}");
        assert_eq!(read_todo(&p.work), before, "TODO.md changed by {line:?}");
    }
}

#[test]
fn apply_takes_milestone_references_and_refuses_a_cycle_whole() {
    let p = proj(&tree());
    let ops = p.work.join("ops.jsonl");

    fs::write(
        &ops,
        concat!(
            "{\"op\":\"add\",\"ref\":\"m\",\"title\":\"Shading\",\"type\":\"milestone\",\"priority\":\"P1\",",
            "\"goal\":\"surfaces shade correctly\",\"milestone\":\"T-001\"}\n",
            "{\"op\":\"add\",\"ref\":\"t\",\"title\":\"Shading pass\",\"priority\":\"P2\",\"difficulty\":\"3\",\"milestone\":\"@m\"}\n",
            "{\"op\":\"set\",\"task\":\"T-004\",\"milestone\":\"@m\"}\n",
        ),
    )
    .unwrap();
    let out = assert_ok(&p, &["apply", "ops.jsonl", "--agent", "planner"]);
    assert_eq!(
        stdout_text(&out),
        "T-005: add ok\nT-006: add ok\nT-004: set ok\n3 operations applied\n"
    );

    let expected = tree().replace(
        "- priority: P2\n- milestone: T-001\n",
        "- priority: P2\n- milestone: T-005\n",
    ) + concat!(
        "\n### T-005 · Shading\n",
        "- status: open\n",
        "- owner: —\n",
        "- priority: P1 · type: milestone\n",
        "- milestone: T-001\n",
        "- goal: surfaces shade correctly\n",
        "- note (2026-11-18, planner): added\n",
        "\n### T-006 · Shading pass\n",
        "- status: open\n",
        "- owner: —\n",
        "- priority: P2 · difficulty: 3\n",
        "- milestone: T-005\n",
        "- note (2026-11-18, planner): added\n",
    );
    assert_eq!(read_todo(&p.work), stamped(&expected));

    // T-001 cannot move under its own descendant: the whole batch is refused.
    fs::write(
        &ops,
        concat!(
            "{\"op\":\"add\",\"title\":\"Another\",\"priority\":\"P2\",\"difficulty\":\"3\",\"milestone\":\"T-002\"}\n",
            "{\"op\":\"set\",\"task\":\"T-001\",\"milestone\":\"T-005\"}\n",
        ),
    )
    .unwrap();
    let before = read_todo(&p.work);
    let out = run(&p, &["--json", "apply", "ops.jsonl", "--agent", "planner"]);
    assert_eq!(error_code(&out), "BAD_VALUE");
    assert_eq!(read_todo(&p.work), before);
}
