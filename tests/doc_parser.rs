#![allow(clippy::expect_used)] // whole file is test code; helpers outside #[test] may expect()

mod common;

use chrono::NaiveDate;
use common::fixture;
use todo::doc::{
    Document, FieldLocation, IdConfig, ProblemKind, ProblemSeverity, Status, TaskId,
    inspect_problems,
};

#[test]
fn parses_clean_basic_fixture_completely() {
    let bytes = fixture("clean_basic.md");
    let doc = Document::parse_bytes(&bytes).expect("valid UTF-8");

    assert!(
        doc.problems.is_empty(),
        "unexpected problems: {:?}",
        doc.problems
    );
    assert!(!doc.blocks_all_writes());
    assert_eq!(doc.declared_format_version, Some(1));
    assert_eq!(doc.effective_format_version(), 1);
    assert_eq!(doc.format_line, Some(1));
    assert_eq!(doc.preamble_range, 0..6);
    assert_eq!(doc.sections.len(), 3);
    assert_eq!(doc.sections[0].name, "1. Now");
    assert_eq!(doc.sections[0].normalized_name(), "Now");
    assert_eq!(doc.sections[1].name, "2) Later");
    assert_eq!(doc.sections[1].normalized_name(), "Later");
    assert_eq!(doc.sections[2].name, "Questions");

    assert_eq!(doc.tasks.len(), 6);
    assert_eq!(doc.highest_id(), Some(6));

    // T-001
    let t1 = doc.task_by_id(TaskId(1)).expect("T-001");
    assert_eq!(t1.title, "Water the tomato plants");
    assert_eq!(t1.separator, " · ");
    assert_eq!(doc.task_section_name(t1), Some("1. Now"));
    assert_eq!(t1.status, Status::Claimed);
    assert_eq!(t1.owner.as_deref(), Some("gardener-bot"));
    assert_eq!(t1.claimed.as_deref(), Some("2026-11-15T09:30+01:00"));
    assert!(t1.parse_claimed_at().is_some());
    assert_eq!(t1.priority.as_deref(), Some("P0"));
    assert_eq!(t1.task_type.as_deref(), Some("chore"));
    assert_eq!(
        t1.task_type_loc,
        Some(FieldLocation::CombinedPriority(
            t1.priority_detail.as_ref().expect("prio").line
        ))
    );
    assert_eq!(t1.area.as_deref(), Some("greenhouse"));
    assert_eq!(
        t1.area_loc,
        Some(FieldLocation::CombinedPriority(
            t1.priority_detail.as_ref().expect("prio").line
        ))
    );
    assert_eq!(t1.files.as_deref(), Some("greenhouse/bed1.txt"));
    assert_eq!(
        t1.problem.as_deref(),
        Some("soil moisture dropped below 20%")
    );
    assert_eq!(t1.fix.as_deref(), Some("run drip line for 10 minutes"));
    assert_eq!(t1.accept.as_deref(), Some("moisture reads above 45%"));
    assert_eq!(t1.unknown_fields.len(), 1);
    assert_eq!(t1.unknown_fields[0].key, "custom_tag");
    assert_eq!(t1.unknown_fields[0].value, "morning-shift");
    assert_eq!(t1.field_value("CUSTOM_TAG"), Some("morning-shift"));
    assert_eq!(t1.notes.len(), 2);
    assert_eq!(
        t1.notes[0].date,
        NaiveDate::from_ymd_opt(2026, 11, 15).expect("date")
    );
    assert_eq!(t1.notes[0].agent, "coordinator");
    assert_eq!(t1.notes[0].text, "added");
    assert_eq!(t1.notes[1].agent, "gardener-bot");
    assert_eq!(t1.notes[1].text, "started watering");
    // Trailing blank lines excluded, but internal prose & indented sub-item included.
    assert_eq!(
        doc.line_doc.lines[t1.block_range.end - 1].text,
        "  - indented sub-item is not a field"
    );

    // T-002: standalone type/area, nobody owner `—`, depends on T-001 (which is claimed -> not satisfied)
    let t2 = doc.task_by_id(TaskId(2)).expect("T-002");
    assert_eq!(t2.status, Status::Open);
    assert_eq!(t2.owner, None);
    assert_eq!(t2.task_type.as_deref(), Some("maintenance"));
    assert!(matches!(t2.task_type_loc, Some(FieldLocation::OwnLine(_))));
    assert_eq!(t2.area.as_deref(), Some("fence"));
    assert!(matches!(t2.area_loc, Some(FieldLocation::OwnLine(_))));
    assert_eq!(t2.dependency_ids(), vec![TaskId(1)]);
    assert!(!doc.dependencies_satisfied(t2, None));

    // All nobody forms (`-`, `none`, empty) and remaining statuses (`blocked`, `done`, `dropped`)
    let t3 = doc.task_by_id(TaskId(3)).expect("T-003");
    assert_eq!(t3.status, Status::Blocked);
    assert_eq!(t3.owner, None);

    let t4 = doc.task_by_id(TaskId(4)).expect("T-004");
    assert_eq!(t4.status, Status::Done);
    assert_eq!(t4.owner.as_deref(), Some("helper-2"));
    assert_eq!(t4.commit, vec!["abc1234", "def5678"]);

    let t5 = doc.task_by_id(TaskId(5)).expect("T-005");
    assert_eq!(t5.status, Status::Dropped);
    assert_eq!(t5.owner, None);

    let t6 = doc.task_by_id(TaskId(6)).expect("T-006");
    assert_eq!(t6.status, Status::Open);
    assert_eq!(t6.owner, None);
    assert_eq!(t6.task_type.as_deref(), Some("question"));
}

#[test]
fn messy_fixture_ignores_fences_comments_and_warns_only_on_fake_tasks() {
    let bytes = fixture("messy_crlf_bom.md");
    let doc = Document::parse_bytes(&bytes).expect("valid UTF-8");

    assert!(!doc.blocks_all_writes());
    assert_eq!(doc.declared_format_version, Some(1));
    assert_eq!(doc.sections.len(), 1);
    assert_eq!(doc.sections[0].name, "10. Prep Work");
    assert_eq!(doc.tasks.len(), 2);
    assert_eq!(doc.tasks[0].id, TaskId(10));
    assert_eq!(doc.tasks[0].title, "Bake sourdough bread");
    assert_eq!(doc.tasks[0].unknown_fields.len(), 1);
    assert_eq!(doc.tasks[0].unknown_fields[0].key, "custom-field_1");
    assert_eq!(doc.tasks[0].unknown_fields[0].value, "hydration 75%");
    assert!(doc.tasks[0].notes.is_empty());
    assert_eq!(doc.tasks[1].id, TaskId(14));
    assert_eq!(doc.tasks[1].title, "Clean the mixer");

    // Only the 3 probable-mistake headings (`T11`, `T-12NoSpace`, `T-13 ·   `) produce warnings;
    // `### ADR-001` does not.
    assert_eq!(doc.problems.len(), 3);
    for p in &doc.problems {
        assert_eq!(p.severity, ProblemSeverity::Warning);
        assert_eq!(p.kind, ProblemKind::HeadingProbableMistake);
    }
    // T-010 block ends right before `### T11 Missing hyphen...`, excluding blank lines.
    assert_eq!(
        doc.line_doc.lines[doc.tasks[0].block_range.end - 1].text,
        "Some notes with `### T-996 · inline` text."
    );
}

#[test]
fn mixed_fixture_handles_omitted_format_lenient_ids_separators_and_presection_task() {
    let bytes = fixture("no_final_newline_mixed.md");
    let doc = Document::parse_bytes(&bytes).expect("valid UTF-8");

    assert!(
        doc.problems.is_empty(),
        "unexpected problems: {:?}",
        doc.problems
    );
    assert_eq!(doc.declared_format_version, None);
    assert_eq!(doc.effective_format_version(), 1);
    assert_eq!(doc.preamble_range, 0..1);
    assert_eq!(doc.sections.len(), 1);
    assert_eq!(doc.tasks.len(), 4);

    let t7 = &doc.tasks[0];
    assert_eq!(t7.id, TaskId(7));
    assert_eq!(t7.raw_id, "t-7");
    assert_eq!(t7.separator, " - ");
    assert_eq!(t7.title, "Task before any section — 日本語テスト");
    assert_eq!(t7.section, None);
    assert_eq!(t7.status, Status::Open); // missing status defaults to open
    assert_eq!(t7.dependency_ids(), vec![TaskId(12), TaskId(14)]);

    let t12 = &doc.tasks[1];
    assert_eq!(t12.id, TaskId(12));
    assert_eq!(t12.separator, ": ");
    assert_eq!(t12.section, Some(0));

    let t14 = &doc.tasks[2];
    assert_eq!(t14.id, TaskId(14));
    assert_eq!(t14.separator, " — ");

    let t15 = &doc.tasks[3];
    assert_eq!(t15.id, TaskId(15));
    assert_eq!(t15.separator, " – ");
    assert_eq!(t15.title, "En dash separator without final newline");
}

#[test]
fn detects_managed_block() {
    let bytes = fixture("managed_block.md");
    let doc = Document::parse_bytes(&bytes).expect("valid UTF-8");
    assert!(doc.problems.is_empty());
    let block = doc.managed_block.expect("managed block");
    assert_eq!(block.begin_line, 4);
    assert_eq!(block.end_line, 7);
}

#[test]
fn reports_all_file_level_refusals_from_format_section_13() {
    // 1. Invalid UTF-8
    let bad_utf8 = fixture("bad_utf8.md");
    let utf8_probs = inspect_problems(&bad_utf8, IdConfig::default());
    assert_eq!(utf8_probs.len(), 1);
    assert!(utf8_probs[0].blocks_all_writes());
    assert!(matches!(
        utf8_probs[0].kind,
        ProblemKind::InvalidUtf8 { .. }
    ));
    assert!(
        utf8_probs[0]
            .format_with_path("TODO.md")
            .starts_with("TODO.md:4: invalid UTF-8 at byte ")
    );

    // 2. A format line naming a version this build does not know (a newer format)
    let v99 = fixture("bad_version_99.md");
    let v2_doc = Document::parse_bytes(&v99).expect("valid UTF-8");
    assert!(v2_doc.blocks_all_writes());
    assert_eq!(v2_doc.declared_format_version, Some(99));
    assert_eq!(v2_doc.tasks.len(), 1); // read commands still work
    assert!(matches!(
        v2_doc.problems[0].kind,
        ProblemKind::UnknownFormatVersion { ref raw } if raw == "99"
    ));
    assert!(
        v2_doc.problems[0]
            .format_with_path("TODO.md")
            .starts_with("TODO.md:2: ")
    );

    // 3. Conflict markers
    let conflict = fixture("bad_conflict_markers.md");
    let conflict_doc = Document::parse_bytes(&conflict).expect("valid UTF-8");
    assert!(conflict_doc.blocks_all_writes());
    let conflict_lines: Vec<usize> = conflict_doc
        .problems
        .iter()
        .filter(|p| p.kind == ProblemKind::ConflictMarker)
        .map(|p| p.line)
        .collect();
    assert_eq!(conflict_lines, vec![5, 7, 9]);

    // 4. Unclosed code fence
    let fence = fixture("bad_unclosed_fence.md");
    let fence_doc = Document::parse_bytes(&fence).expect("valid UTF-8");
    assert!(fence_doc.blocks_all_writes());
    assert_eq!(fence_doc.problems[0].kind, ProblemKind::UnclosedCodeFence);
    assert_eq!(fence_doc.problems[0].line, 6);

    // 5. Unclosed HTML comment
    let comment = fixture("bad_unclosed_comment.md");
    let comment_doc = Document::parse_bytes(&comment).expect("valid UTF-8");
    assert!(comment_doc.blocks_all_writes());
    assert_eq!(
        comment_doc.problems[0].kind,
        ProblemKind::UnclosedHtmlComment
    );
    assert_eq!(comment_doc.problems[0].line, 6);
}

#[test]
fn reports_task_level_refusals_and_cross_archive_duplicates() {
    let bytes = fixture("bad_task_problems.md");
    let doc = Document::parse_bytes(&bytes).expect("valid UTF-8");

    assert!(!doc.blocks_all_writes());
    assert!(doc.blocks_task_write(TaskId(1)));
    assert!(!doc.blocks_task_write(TaskId(2)));

    assert!(doc.problems.iter().any(|p| matches!(
        p.kind,
        ProblemKind::RepeatedField { id: TaskId(1), ref field, .. } if field == "status"
    )));
    assert!(doc.problems.iter().any(|p| matches!(
        p.kind,
        ProblemKind::DuplicateTaskId {
            id: TaskId(1),
            first_line: 4
        }
    )));
    assert!(doc.problems.iter().any(|p| matches!(
        p.kind,
        ProblemKind::UnknownStatus { id: TaskId(1), ref value } if value == "paused"
    )));
    assert!(doc.problems.iter().any(|p| matches!(
        p.kind,
        ProblemKind::RepeatedField { id: TaskId(1), ref field, .. } if field == "type"
    )));
    assert!(
        doc.problems
            .iter()
            .any(|p| p.kind == ProblemKind::HeadingProbableMistake
                && p.severity == ProblemSeverity::Warning)
    );

    // Archive duplicate check
    let main_doc = Document::parse_bytes(&fixture("clean_basic.md")).expect("clean");
    let archive_doc =
        Document::parse_bytes(b"## Archive\n### T-002 \xC2\xB7 Archived copy\n- status: done\n")
            .expect("archive");
    let archive_dups = main_doc.check_archive_duplicates(&archive_doc);
    assert_eq!(archive_dups.len(), 1);
    assert!(archive_dups[0].blocks_task(TaskId(2)));
    assert!(!archive_dups[0].blocks_task(TaskId(1)));
}
