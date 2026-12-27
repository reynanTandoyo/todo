//! Tests of the rules around the parsed document: IDs, sections, the order of fields, dependencies, the
//! verified edit and agent names.

#![allow(clippy::expect_used)] // whole file is test code; helpers outside #[test] may expect()

mod common;

use common::fixture;
use std::fs;
use tempfile::TempDir;
use todo::doc::{
    CANONICAL_FIELD_ORDER, Document, IdConfig, LineEdit, ProblemKind, SectionLookup, Status,
    TaskChangeIntent, TaskId, agent_names_equal, is_valid_agent_name, strip_section_number,
    verify_task_edits,
};

#[test]
fn id_config_parses_flexible_inputs_and_formats_canonically() {
    let cfg = IdConfig::default();
    for raw in ["12", "t12", "T12", "T-12", "t-12", "T-012", "t-0012"] {
        assert_eq!(cfg.parse_user_id(raw), Some(TaskId(12)), "failed for {raw}");
    }
    assert_eq!(cfg.parse_user_id("ADR-12"), None);
    assert_eq!(cfg.parse_user_id("T-"), None);
    assert_eq!(cfg.format_id(TaskId(7)), "T-007");
    assert_eq!(cfg.format_id(TaskId(1000)), "T-1000");

    let custom = IdConfig::new("bug", 4);
    assert_eq!(custom.parse_user_id("12"), Some(TaskId(12)));
    assert_eq!(custom.parse_user_id("bug12"), Some(TaskId(12)));
    assert_eq!(custom.parse_user_id("BUG-0012"), Some(TaskId(12)));
    assert_eq!(custom.parse_user_id("T-12"), None);
    assert_eq!(custom.format_id(TaskId(12)), "BUG-0012");
    assert_eq!(custom.format_id(TaskId(12345)), "BUG-12345");
}

#[test]
fn section_matching_ignores_leading_numbers_and_case() {
    let bytes = fixture("clean_basic.md");
    let doc = Document::parse_bytes(&bytes).expect("parse");

    assert_eq!(strip_section_number("12. Phase 2"), "Phase 2");
    assert_eq!(strip_section_number("3) Backlog"), "Backlog");
    assert_eq!(strip_section_number("2026 Roadmap"), "2026 Roadmap");

    assert_eq!(doc.find_section("now"), SectionLookup::Found(0));
    assert_eq!(doc.find_section("1. Now"), SectionLookup::Found(0));
    assert_eq!(doc.find_section("Later"), SectionLookup::Found(1));
    assert_eq!(doc.find_section("quest"), SectionLookup::Found(2));
    assert_eq!(doc.find_section("missing"), SectionLookup::NotFound);

    let amb_doc = Document::parse_bytes(b"## 1. API Core\n## 2. API CLI\n").expect("parse");
    assert_eq!(
        amb_doc.find_section("api"),
        SectionLookup::Ambiguous(vec![0, 1])
    );
}

#[test]
fn canonical_field_order_and_insertion_lines_follow_format_section_10() {
    assert_eq!(
        CANONICAL_FIELD_ORDER,
        &[
            "status",
            "owner",
            "claimed",
            "session",
            "priority",
            "difficulty",
            "type",
            "area",
            "milestone",
            "about",
            "goal",
            "why",
            "summary",
            "final",
            "depends",
            "files",
            "read",
            "problem",
            "fix",
            "steps",
            "accept",
            "verify",
            "attempts",
            "verified",
            "commit"
        ]
    );

    let sample = b"## Tasks\n### T-001 \xC2\xB7 Example\n- status: open\n- priority: P1 \xC2\xB7 type: bug\n- accept: works\n- custom_a: 1\n";
    let doc = Document::parse_bytes(sample).expect("parse");
    let task = doc.task_by_id(TaskId(1)).expect("T-001");

    // `owner` goes right after `status` (line 2 -> insert at 3).
    assert_eq!(task.insert_line_for_field("owner"), 3);
    // `area` goes right after combined `priority`/`type` (line 3 -> insert at 4).
    assert_eq!(task.insert_line_for_field("area"), 4);
    // `why` comes after `goal` (and `area`, `milestone`, `about`) and before `depends`/`problem`;
    // with none of those lines present, it goes right after the combined `priority`/`type` line.
    assert_eq!(task.insert_line_for_field("why"), 4);
    // `commit` goes right after `accept` (line 4 -> insert at 5).
    assert_eq!(task.insert_line_for_field("commit"), 5);
    // Another unknown field goes after `custom_a` (line 5 -> insert at 6).
    assert_eq!(task.insert_line_for_field("custom_b"), 6);
    // Notes append at end of block.
    assert_eq!(task.note_insert_line(), 6);
}

#[test]
fn why_is_read_as_its_own_field_from_a_hand_written_line() {
    // A `why` line written by hand before v0.6 was an unknown field; it is now read as `why`
    // (R-WRITE-17), and an empty `- why:` means no value (line kept, value absent).
    let sample = b"## Tasks\n### T-001 \xC2\xB7 Example\n- status: open\n- priority: P1\n- why: the renderer has no shading stage yet\n- depends: T-002\n- problem: none\n- custom_a: 1\n### T-002 \xC2\xB7 Empty why\n- status: open\n- why:\n";
    let doc = Document::parse_bytes(sample).expect("parse");
    assert!(
        doc.problems.is_empty(),
        "unexpected problems: {:?}",
        doc.problems
    );

    let t1 = doc.task_by_id(TaskId(1)).expect("T-001");
    assert_eq!(
        t1.why.as_deref(),
        Some("the renderer has no shading stage yet")
    );
    assert_eq!(t1.why_line, Some(4));
    assert_eq!(
        t1.field_value("why"),
        Some("the renderer has no shading stage yet")
    );
    assert!(t1.unknown_fields.iter().all(|f| f.key != "why"));
    // Unrelated unknown fields are still kept as written.
    assert_eq!(t1.unknown_fields.len(), 1);
    assert_eq!(t1.unknown_fields[0].key, "custom_a");
    // A new `depends` line would go after `why`, which comes before `depends` in §10.
    assert_eq!(t1.insert_line_for_field("depends"), 5);

    let t2 = doc.task_by_id(TaskId(2)).expect("T-002");
    assert_eq!(t2.why, None);
    assert_eq!(t2.why_line, Some(10));
    assert_eq!(t2.field_value("why"), None);
}

#[test]
fn repeated_why_line_is_a_repeated_field_problem() {
    let doc = Document::parse_bytes(b"## Tasks\n### T-001 \xC2\xB7 Twice\n- why: a\n- why: b\n")
        .expect("parse");
    assert!(
        doc.problems.iter().any(|p| matches!(
            &p.kind,
            ProblemKind::RepeatedField { field, .. } if field == "why"
        )),
        "expected a repeated `why` problem, got {:?}",
        doc.problems
    );
}

#[test]
fn dependencies_satisfied_checks_current_and_archive_documents() {
    let bytes = fixture("clean_basic.md");
    let doc = Document::parse_bytes(&bytes).expect("parse");

    // T-002 depends on T-001 (claimed) -> not satisfied.
    let t2 = doc.task_by_id(TaskId(2)).expect("T-002");
    assert!(!doc.dependencies_satisfied(t2, None));

    let with_archive_dep = Document::parse_bytes(
        b"## Now\n### T-010 \xC2\xB7 Needs archived task\n- depends: T-004\n",
    )
    .expect("parse");
    let t10 = with_archive_dep.task_by_id(TaskId(10)).expect("T-010");
    // Without archive, T-004 is missing -> not satisfied.
    assert!(!with_archive_dep.dependencies_satisfied(t10, None));
    // With archive (`doc` has T-004 as `done`), satisfied!
    assert!(with_archive_dep.dependencies_satisfied(t10, Some(&doc)));
}

#[test]
fn task_level_verification_allows_intended_edit_and_rejects_unintended_changes() {
    let dir = TempDir::new().expect("tempdir");
    let path = dir.path().join("TODO.md");
    let orig_bytes = fixture("clean_basic.md");
    fs::write(&path, &orig_bytes).expect("write");

    let doc = Document::parse_bytes(&orig_bytes).expect("parse");
    let t1 = doc.task_by_id(TaskId(1)).expect("T-001");
    let status_line = t1.status_line.expect("status line");

    // 1. Intended single-task edit passes both byte and parsed-task verification.
    let ok_edit = [LineEdit::replace_line(status_line, "- status: done")];
    let applied = doc
        .apply_and_verify(&ok_edit, &TaskChangeIntent::modify_one(TaskId(1)))
        .expect("verified edit");
    assert!(applied.changed);
    assert_eq!(
        applied.doc.task_by_id(TaskId(1)).expect("T-001").status,
        Status::Done
    );

    // 2. Claiming intent is only T-002 when editing T-001 fails task verification.
    let wrong_intent = doc.apply_and_verify(&ok_edit, &TaskChangeIntent::modify_one(TaskId(2)));
    assert!(wrong_intent.is_err());

    // 3. Opening an unclosed fence inside T-001 (which swallows T-002..T-006) fails verification.
    let bad_fence_edit = [LineEdit::insert(
        t1.note_insert_line(),
        vec!["```".to_string()],
    )];
    let fence_err = doc.apply_and_verify(&bad_fence_edit, &TaskChangeIntent::modify_one(TaskId(1)));
    assert!(fence_err.is_err());

    // 4. Adding a task with matching add_one intent passes.
    let sec_end = doc.sections[0].content_end;
    let add_edit = [LineEdit::insert(
        sec_end,
        vec![
            String::new(),
            "### T-007 · Mulch the strawberry patch".to_string(),
            "- status: open".to_string(),
        ],
    )];
    let added = doc
        .apply_and_verify(&add_edit, &TaskChangeIntent::add_one(TaskId(7)))
        .expect("add T-007");
    assert_eq!(added.doc.tasks.len(), 7);

    // 5. Removing T-005 with remove_many intent passes; removing without intent fails.
    let t5 = doc.task_by_id(TaskId(5)).expect("T-005");
    let remove_edit = [LineEdit::remove(t5.block_range.clone())];
    assert!(
        doc.apply_and_verify(&remove_edit, &TaskChangeIntent::default())
            .is_err()
    );
    let removed = doc
        .apply_and_verify(&remove_edit, &TaskChangeIntent::remove_many([TaskId(5)]))
        .expect("remove T-005");
    assert!(removed.doc.task_by_id(TaskId(5)).is_none());

    // 6. Direct verify_task_edits catches reordering untouched tasks.
    let reordered = Document::parse_bytes(
        b"## Now\n### T-002 \xC2\xB7 Repair the wooden gate\n### T-001 \xC2\xB7 Water the tomato plants\n",
    )
    .expect("reordered");
    let simple_orig = Document::parse_bytes(
        b"## Now\n### T-001 \xC2\xB7 Water the tomato plants\n### T-002 \xC2\xB7 Repair the wooden gate\n",
    )
    .expect("orig");
    assert!(verify_task_edits(&simple_orig, &reordered, &TaskChangeIntent::default()).is_err());

    // Original temp file remained untouched throughout failed verifications.
    assert_eq!(fs::read(&path).expect("read"), orig_bytes);
}

#[test]
fn validates_agent_names_per_format_section_11() {
    assert!(is_valid_agent_name("agent-ui-1"));
    assert!(is_valid_agent_name("Claude_Code.v2"));
    assert!(is_valid_agent_name(&"a".repeat(64)));
    assert!(!is_valid_agent_name(""));
    assert!(!is_valid_agent_name(&"a".repeat(65)));
    assert!(!is_valid_agent_name("agent 1"));
    assert!(!is_valid_agent_name("agent/1"));
    assert!(agent_names_equal("Agent-1", "agent-1"));
}

#[test]
fn attempts_and_verified_are_typed_fields_on_their_own_line_and_on_the_priority_line() {
    // T-177: read as fields of their own, like `final` and `verify`, not as unknown fields.
    let sample = b"## Tasks\n### T-001 \xC2\xB7 Example\n- status: open\n- priority: P1 \xC2\xB7 attempts: 2\n- verified: 2026-11-15\n- accept: works\n";
    let doc = Document::parse_bytes(sample).expect("parse");
    let task = doc.task_by_id(TaskId(1)).expect("T-001");

    assert_eq!(task.attempts.as_deref(), Some("2"));
    assert_eq!(task.verified.as_deref(), Some("2026-11-15"));
    assert_eq!(task.field_value("attempts"), Some("2"));
    assert_eq!(task.field_value("verified"), Some("2026-11-15"));
    assert!(task.unknown_fields.is_empty(), "{:?}", task.unknown_fields);
}
