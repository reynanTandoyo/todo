//! CLI tests for `todo idea`, and for ideas in `next` and `summary`.

mod common;
#[path = "support/idea.rs"]
mod idea_support;

use common::{stderr_text, stdout_text};
use idea_support::{HEADER, PLAIN_IDEA, Project, error_code, with_idea, work_only};

#[test]
fn idea_needs_no_priority_and_creates_the_ideas_section_at_the_end() {
    // `required_fields` names priority, so an entry without one would be refused for a task.
    let p = Project::new(&work_only()).with_config("required_fields = [\"priority\"]\n");
    let out = p.run(
        "alice",
        &["idea", "Hot-reload shaders while the scene runs"],
    );
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_text(&out));
    assert_eq!(stdout_text(&out), "T-002: idea ok\n");

    let text = p.text();
    // Every write adds the tool stamp (R-VER-1), idea included.
    assert!(text.contains("<!-- todo-tool: "), "{text}");
    assert!(
        text.ends_with(
            "- note (2026-11-15, planner): added\n\n## Ideas\n\n\
             ### T-002 · Hot-reload shaders while the scene runs\n\
             - status: open\n- owner: —\n- type: idea\n- note (2026-11-18, alice): added\n"
        ),
        "{text}"
    );

    // A second idea goes to the end of the existing section, and the JSON answer names it.
    let (code, json) = p.run_json("alice", &["idea", "Procedural sky"]);
    assert_eq!(code, Some(0));
    assert_eq!(json["data"]["id"], "T-003");
    assert_eq!(json["data"]["type"], "idea");
    assert_eq!(json["data"]["section"], "Ideas");
    assert_eq!(json["data"]["status"], "open");
    assert!(json["data"]["priority"].is_null());
    assert_eq!(p.text().matches("## Ideas").count(), 1);
}

#[test]
fn idea_goes_to_idea_section_from_todo_toml() {
    let p = Project::new(&format!("{}\n## Parking Lot\n\n", work_only()))
        .with_config("idea_section = \"Parking Lot\"\n");
    let out = p.run("alice", &["idea", "Ray tracing for reflections"]);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_text(&out));

    let text = p.text();
    assert!(!text.contains("## Ideas"), "{text}");
    let heading = text.find("## Parking Lot").expect("section kept");
    let entry = text
        .find("### T-002 · Ray tracing for reflections")
        .expect("idea added");
    assert!(entry > heading, "{text}");
    assert!(
        text.contains("- type: idea\n- note (2026-11-18, alice): added\n"),
        "{text}"
    );
}

#[test]
fn idea_about_names_an_existing_entry_and_refuses_an_unknown_one() {
    let p = Project::new(&work_only());

    // A lenient ID is written in canonical form.
    let out = p.run("alice", &["idea", "Cache parsed files", "--about", "t1"]);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_text(&out));
    assert!(
        p.text()
            .contains("- type: idea\n- about: T-001\n- note (2026-11-18, alice): added\n"),
        "{}",
        p.text()
    );

    // An ID that doesn't exist is refused and leaves the file byte-identical.
    let before = p.text();
    let (code, json) = p.run_json("alice", &["idea", "Missing target", "--about", "T-099"]);
    assert_eq!(code, Some(1));
    assert_eq!(error_code(&json), "NOT_FOUND");
    assert_eq!(p.text(), before);
}

#[test]
fn idea_refuses_the_title_of_an_active_task_or_idea() {
    let p = Project::new(&work_only());
    let out = p.run("alice", &["idea", "Cache parsed files"]);
    assert_eq!(out.status.code(), Some(0), "stderr: {}", stderr_text(&out));

    let before = p.text();
    let (code, json) = p.run_json("alice", &["idea", "cache parsed files"]);
    assert_eq!(code, Some(1));
    assert_eq!(error_code(&json), "DUPLICATE_TITLE");

    let (code, json) = p.run_json("alice", &["idea", "Draw the test scene"]);
    assert_eq!(code, Some(1));
    assert_eq!(error_code(&json), "DUPLICATE_TITLE");
    assert_eq!(p.text(), before);
}

#[test]
fn next_never_returns_an_idea_even_one_the_agent_holds() {
    // The idea has the highest priority and the earliest position, and is claimed by alice.
    let claimed_idea = "\
### T-002 · Cache parsed files
- status: claimed
- owner: alice
- claimed: 2026-11-18T09:00+01:00
- priority: P0 · type: idea
- note (2026-11-15, planner): added
";
    let p = Project::new(&with_idea(claimed_idea));

    let (code, json) = p.run_json("alice", &["next"]);
    assert_eq!(code, Some(0));
    assert_eq!(json["data"]["task"]["id"], "T-001", "{json}");
    assert_ne!(json["data"]["task"]["id"], "T-002");

    let (_, json) = p.run_json("", &["next"]);
    assert_eq!(json["data"]["task"]["id"], "T-001", "{json}");

    // With only an idea left, nothing is handed out.
    let only_idea = format!("{HEADER}\n## Ideas\n\n{PLAIN_IDEA}");
    let q = Project::new(&only_idea);
    let (code, json) = q.run_json("alice", &["next"]);
    assert_eq!(code, Some(0));
    assert!(json["data"]["task"].is_null(), "{json}");
}

#[test]
fn summary_counts_ideas_apart_from_open_work() {
    let content = format!(
        "{HEADER}
## Work

### T-001 · Draw the test scene
- status: open
- owner: —
- priority: P1 · difficulty: 2
- type: feature

### T-002 · Light the scene
- status: open
- owner: —
- priority: P1 · difficulty: 2

### T-003 · Old task
- status: done
- owner: alice
- priority: P2

## Ideas

### T-004 · Hot-reload shaders
- status: open
- owner: —
- priority: P0
- type: idea

### T-005 · Procedural sky
- status: open
- owner: —
- type: idea

### T-006 · Dropped thought
- status: dropped
- owner: —
- type: idea
"
    );
    let p = Project::new(&content);

    let (code, json) = p.run_json("alice", &["summary"]);
    assert_eq!(code, Some(0));
    let counts = &json["data"]["counts"];
    assert_eq!(counts["total"], 3, "{json}");
    assert_eq!(counts["open"], 2, "{json}");
    assert_eq!(counts["done"], 1, "{json}");
    assert_eq!(counts["dropped"], 0, "{json}");
    assert_eq!(counts["ideas"], 2, "{json}");
    // The P0 idea is not counted as open work, and not listed as ready.
    assert_eq!(
        json["data"]["open_by_priority"],
        serde_json::json!([{"priority": "P1", "count": 2}]),
        "{json}"
    );
    let ready: Vec<&str> = json["data"]["next_ready"]
        .as_array()
        .expect("next_ready")
        .iter()
        .filter_map(|r| r["id"].as_str())
        .collect();
    assert_eq!(ready, ["T-001", "T-002"]);

    let out = p.run("alice", &["summary"]);
    let text = stdout_text(&out);
    assert_eq!(out.status.code(), Some(0));
    assert!(
        text.starts_with("TODO.md: 3 total (open 2, claimed 0, blocked 0, done 1, dropped 0)\n"),
        "{text}"
    );
    assert!(text.contains("\nideas: 2 (not work;"), "{text}");
    assert!(text.lines().count() <= 40, "{text}");
}

#[test]
fn summary_has_no_ideas_line_without_ideas() {
    let p = Project::new(&work_only());
    let out = p.run("alice", &["summary"]);
    assert!(
        !stdout_text(&out).contains("ideas:"),
        "{}",
        stdout_text(&out)
    );
    let (_, json) = p.run_json("alice", &["summary"]);
    assert_eq!(json["data"]["counts"]["ideas"], 0);
}
