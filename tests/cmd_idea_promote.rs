//! Tests for `todo promote`, which turns an idea into a task (T-097; R-KIND-1, R-KIND-3).

mod common;
#[path = "support/idea.rs"]
mod idea_support;

use common::{stderr_text, stdout_text};
use idea_support::{HEADER, PLAIN_IDEA, Project, error_code, with_idea, work_only};

#[test]
fn promote_turns_an_idea_into_a_task_with_a_note() {
    let idea = "\
### T-002 · Cache parsed files
- status: open
- owner: —
- type: idea
- about: T-001
- note (2026-11-15, planner): added
";
    let p = Project::new(&with_idea(idea));
    let out = p.run(
        "alice",
        &["promote", "T-002", "--priority", "P0", "--difficulty", "3"],
    );
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_text(&out));
    assert_eq!(stdout_text(&out), "T-002: promote ok\n");

    // `type: idea` is gone; the priority is set; `about` and the old notes stay; the note is new.
    assert!(
        p.text().ends_with(
            "### T-002 · Cache parsed files\n\
             - status: open\n\
             - owner: —\n\
             - priority: P0 · difficulty: 3\n\
             - about: T-001\n\
             - note (2026-11-15, planner): added\n\
             - note (2026-11-18, alice): promoted from idea\n"
        ),
        "{}",
        p.text()
    );

    // With its level from `--difficulty` the promoted task is ordinary work: `next` hands it out
    // first, as the only P0 task (R-LEVEL-1).
    let (_, json) = p.run_json("alice", &["next"]);
    assert_eq!(json["data"]["task"]["id"], "T-002", "{json}");
}

#[test]
fn promote_json_shows_a_plain_task_with_the_new_priority() {
    let p = Project::new(&with_idea(PLAIN_IDEA));
    let (code, json) = p.run_json(
        "alice",
        &["promote", "T-002", "--priority", "P2", "--difficulty", "3"],
    );
    assert_eq!(code, Some(0), "{json}");
    assert_eq!(json["data"]["id"], "T-002");
    assert!(json["data"]["type"].is_null(), "{json}");
    assert_eq!(json["data"]["priority"], "P2");
    assert_eq!(json["data"]["status"], "open");
    let last_note = json["data"]["notes"]
        .as_array()
        .and_then(|n| n.last())
        .and_then(|n| n["text"].as_str());
    assert_eq!(last_note, Some("promoted from idea"), "{json}");
}

#[test]
fn promote_keeps_other_parts_of_a_combined_priority_line() {
    let idea = "\
### T-002 · Cache parsed files
- status: open
- owner: —
- priority: P3 · type: idea · area: cli
- note (2026-11-15, planner): added
";
    let p = Project::new(&with_idea(idea));
    let out = p.run(
        "alice",
        &["promote", "T-002", "--priority", "p1", "--difficulty", "3"],
    );
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_text(&out));
    let text = p.text();
    assert!(
        text.contains("- priority: P1 · difficulty: 3 · area: cli\n"),
        "{text}"
    );
    assert!(!text.contains("type: idea"), "{text}");
}

#[test]
fn promote_refuses_an_entry_that_is_not_an_idea() {
    let p = Project::new(&work_only());
    let before = p.text();
    let (code, json) = p.run_json(
        "alice",
        &["promote", "T-001", "--priority", "P1", "--difficulty", "3"],
    );
    assert_eq!(code, Some(1));
    assert_eq!(error_code(&json), "BAD_TRANSITION");
    assert_eq!(p.text(), before);
}

#[test]
fn promote_milestone_must_name_a_milestone_that_exists() {
    let content = format!(
        "{}
### T-010 · Develop the renderer
- status: open
- owner: —
- priority: P1 · type: milestone
- goal: the test scene renders
- note (2026-11-15, planner): added

## Ideas

{PLAIN_IDEA}",
        work_only()
    );
    let p = Project::new(&content);
    let before = p.text();

    let (code, json) = p.run_json(
        "alice",
        &[
            "promote",
            "T-002",
            "--priority",
            "P1",
            "--difficulty",
            "3",
            "--milestone",
            "T-001",
        ],
    );
    assert_eq!(code, Some(1));
    assert_eq!(error_code(&json), "BAD_VALUE");

    let (code, json) = p.run_json(
        "alice",
        &[
            "promote",
            "T-002",
            "--priority",
            "P1",
            "--difficulty",
            "3",
            "--milestone",
            "T-099",
        ],
    );
    assert_eq!(code, Some(1));
    assert_eq!(error_code(&json), "NOT_FOUND");
    assert_eq!(p.text(), before);

    let out = p.run(
        "alice",
        &[
            "promote",
            "T-002",
            "--priority",
            "P1",
            "--difficulty",
            "3",
            "--milestone",
            "T-010",
        ],
    );
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_text(&out));
    assert!(
        p.text().contains(
            "- priority: P1 · difficulty: 3\n- milestone: T-010\n- note (2026-11-15, planner): added\n\
             - note (2026-11-18, alice): promoted from idea\n"
        ),
        "{}",
        p.text()
    );
}

#[test]
fn promote_section_moves_the_task_to_the_end_of_that_section() {
    let content = format!(
        "{HEADER}
## Ideas

{PLAIN_IDEA}
## Backlog

### T-003 · Write the loader
- status: open
- owner: —
- priority: P2
- note (2026-11-15, planner): added
"
    );
    let p = Project::new(&content);
    let out = p.run(
        "alice",
        &[
            "promote",
            "T-002",
            "--priority",
            "P1",
            "--difficulty",
            "3",
            "--section",
            "backlog",
        ],
    );
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_text(&out));

    let text = p.text();
    assert!(
        text.ends_with(
            "## Ideas\n\n## Backlog\n\n\
             ### T-003 · Write the loader\n\
             - status: open\n- owner: —\n- priority: P2\n\
             - note (2026-11-15, planner): added\n\n\
             ### T-002 · Cache parsed files\n\
             - status: open\n- owner: —\n- priority: P1 · difficulty: 3\n\
             - note (2026-11-15, planner): added\n\
             - note (2026-11-18, alice): promoted from idea\n"
        ),
        "{text}"
    );
}

#[test]
fn promote_without_section_leaves_the_entry_where_it_is() {
    let p = Project::new(&with_idea(PLAIN_IDEA));
    let out = p.run(
        "alice",
        &["promote", "T-002", "--priority", "P1", "--difficulty", "3"],
    );
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_text(&out));
    let text = p.text();
    assert!(
        text.ends_with(
            "## Ideas\n\n### T-002 · Cache parsed files\n\
             - status: open\n- owner: —\n- priority: P1 · difficulty: 3\n\
             - note (2026-11-15, planner): added\n\
             - note (2026-11-18, alice): promoted from idea\n"
        ),
        "{text}"
    );
}

#[test]
fn promote_checks_its_arguments_before_writing() {
    let p = Project::new(&with_idea(PLAIN_IDEA));
    let before = p.text();

    // `--priority` is required (usage error, exit 2).
    let out = p.run("alice", &["promote", "T-002"]);
    assert_eq!(out.status.code(), Some(2), "stderr: {}", stderr_text(&out));

    let (code, json) = p.run_json(
        "alice",
        &["promote", "T-002", "--priority", "P9", "--difficulty", "3"],
    );
    assert_eq!(code, Some(1));
    assert_eq!(error_code(&json), "BAD_VALUE");

    let (code, json) = p.run_json(
        "alice",
        &[
            "promote",
            "T-002",
            "--priority",
            "P1",
            "--difficulty",
            "3",
            "--section",
            "Nope",
        ],
    );
    assert_eq!(code, Some(1));
    assert_eq!(error_code(&json), "UNKNOWN_SECTION");
    assert_eq!(p.text(), before);
}

#[test]
fn promote_of_an_idea_claimed_by_someone_else_needs_force() {
    let claimed = "\
### T-002 · Cache parsed files
- status: claimed
- owner: bob
- claimed: 2026-11-18T09:00+01:00
- type: idea
";
    let p = Project::new(&with_idea(claimed));
    let before = p.text();
    let (code, json) = p.run_json(
        "alice",
        &["promote", "T-002", "--priority", "P1", "--difficulty", "3"],
    );
    assert_eq!(code, Some(1));
    assert_eq!(error_code(&json), "NOT_OWNER");
    assert_eq!(p.text(), before);

    let out = p.run(
        "alice",
        &[
            "--force",
            "promote",
            "T-002",
            "--priority",
            "P1",
            "--difficulty",
            "3",
        ],
    );
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_text(&out));
    let text = p.text();
    assert!(text.contains("- owner: bob\n"), "{text}");
    assert!(
        text.contains("- note (2026-11-18, alice): forced promote (owner was bob)\n"),
        "{text}"
    );
}
