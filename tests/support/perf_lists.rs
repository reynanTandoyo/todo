//! The generated 5,000-entry task lists of the performance tests, and the project folder that holds one
//! (T-065, T-105; TEST-9).
#![allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

/// Number of entries in each generated file.
pub const TOTAL_ENTRIES: usize = 5000;

/// Shape of the milestone tree in the variant (T-105). Depth 1 holds the top-level milestones,
/// depth 2 and depth 3 hold nested milestones, and the tasks sit at depth 4, below the depth-3
/// milestones. So a task at depth 4 has three milestones above it.
pub const TOP_MILESTONES: usize = 10;

pub const MIDDLE_PER_TOP: usize = 6;

pub const LOWER_PER_MIDDLE: usize = 5;

pub const FIXTURE: &str = "<!-- TEST FIXTURE: invented data, not a real task list -->\n";

pub fn generate_5000_task_file() -> String {
    let mut out = String::with_capacity(950 * 1024);
    out.push_str(FIXTURE);
    out.push_str("## Now\n");
    for i in 1..=TOTAL_ENTRIES {
        let prio = match i % 4 {
            0 => "P0",
            1 => "P1",
            2 => "P2",
            _ => "P3",
        };
        let status = if i % 10 == 0 { "done" } else { "open" };
        let owner = if status == "done" { "alice" } else { "—" };
        let _ = writeln!(
            out,
            "\n### T-{i:04} · Generated benchmark task {i}\n\
- status: {status}\n\
- owner: {owner}\n\
- priority: {prio} · type: task · area: core"
        );
        if i > 1 && i % 5 == 0 {
            let _ = writeln!(out, "- depends: T-{:04}", i - 1);
        }
        out.push_str("- accept: completes within NFR-3 budget\n");
        if i % 4 == 0 {
            out.push_str("- note (2026-01-15, alice): initial triage note for benchmark task\n");
        }
    }
    out
}

/// Writes a milestone heading and its fields. `parent` is the ID of the milestone above it.
pub fn push_milestone(out: &mut String, id: usize, parent: Option<usize>) {
    let _ = writeln!(
        out,
        "\n### T-{id:04} · Generated benchmark milestone {id}\n\
- status: open\n\
- owner: —\n\
- priority: P1 · type: milestone"
    );
    if let Some(parent) = parent {
        let _ = writeln!(out, "- milestone: T-{parent:04}");
    }
    let _ = writeln!(out, "- goal: generated goal for milestone {id}");
}

/// The one-sentence `summary` that every task of the described variant carries (R-WRITE-19).
pub const SUMMARY: &str = "A short plain sentence that says what this piece of work is about, so a \
    reader of the page knows it without opening the file.";

/// The milestone-tree file of T-105: the same 5,000 entries as [`generate_5000_task_file`], but the
/// first 370 are milestones in three nested levels and the other 4,630 are tasks at depth 4. IDs
/// follow the file order: top-level milestones, then depth 2, then depth 3, then the tasks.
pub fn generate_milestone_tree_file() -> String {
    generate_milestone_tree(false, false)
}

/// The planning file of T-165: the milestone tree of [`generate_milestone_tree_file`], extended so
/// that every task is a level-1 task with its files and detail, and a third of the tasks share one
/// file. The detail makes the file about three times larger, so the T-105 budgets keep their own
/// file.
pub fn generate_planned_milestone_tree_file() -> String {
    generate_milestone_tree(true, false)
}

/// The milestone-tree file of T-204: the tree of [`generate_milestone_tree_file`] with a `summary`
/// on every task and a done note on every done task, as the report of a real project reads them.
pub fn generate_described_milestone_tree_file() -> String {
    generate_milestone_tree(false, true)
}

/// Builds the milestone tree; `extended` adds the level, the files and the detail of T-165, and
/// `described` adds the summary and the done note of T-204.
pub fn generate_milestone_tree(extended: bool, described: bool) -> String {
    let middle_count = TOP_MILESTONES * MIDDLE_PER_TOP;
    let lower_count = middle_count * LOWER_PER_MIDDLE;
    let milestone_count = TOP_MILESTONES + middle_count + lower_count;
    let task_count = TOTAL_ENTRIES - milestone_count;

    // ID of the k-th milestone at each depth (0-based), and of the t-th task.
    let middle_id = |k: usize| TOP_MILESTONES + 1 + k;
    let lower_id = |j: usize| TOP_MILESTONES + middle_count + 1 + j;
    let task_id = |t: usize| milestone_count + 1 + t;

    let mut out = String::with_capacity(1400 * 1024);
    out.push_str(FIXTURE);
    if extended {
        out.push_str("<!-- todo-format: 3 -->\n");
    } else {
        out.push_str("<!-- todo-format: 2 -->\n");
    }
    out.push_str("## Now\n");

    for top in 0..TOP_MILESTONES {
        push_milestone(&mut out, top + 1, None);
    }
    for k in 0..middle_count {
        push_milestone(&mut out, middle_id(k), Some(k / MIDDLE_PER_TOP + 1));
    }
    for j in 0..lower_count {
        push_milestone(&mut out, lower_id(j), Some(middle_id(j / LOWER_PER_MIDDLE)));
    }

    for t in 0..task_count {
        let id = task_id(t);
        let parent = lower_id(t % lower_count);
        let prio = match id % 4 {
            0 => "P0",
            1 => "P1",
            2 => "P2",
            _ => "P3",
        };
        let status = if id % 10 == 0 { "done" } else { "open" };
        let owner = if status == "done" { "alice" } else { "—" };
        let _ = writeln!(
            out,
            "\n### T-{id:04} · Generated benchmark task {id}\n\
- status: {status}\n\
- owner: {owner}\n\
- priority: {prio} · type: task · area: core\n\
- milestone: T-{parent:04}"
        );
        if described {
            let _ = writeln!(out, "- summary: {SUMMARY}");
        }
        if extended {
            // A third of the tasks share one file, and every other task names its own (T-165).
            let files = if t % 3 == 0 {
                "src/shared/common.rs".to_string()
            } else {
                format!("src/gen/t{id:04}.rs")
            };
            let _ = writeln!(
                out,
                "- difficulty: 1\n\
- files: {files}\n\
- why: the benchmark task is part of the timed tree\n\
- verify: cargo test --release --test perf"
            );
            // Level 1 needs the steps as indented numbered lines (T-152, R-DETAIL-1).
            out.push_str("- steps:\n  1. open the file\n  2. make the change\n");
        }
        if id > milestone_count + 1 && id % 5 == 0 {
            let _ = writeln!(out, "- depends: T-{:04}", id - 1);
        }
        out.push_str("- accept: completes within NFR-3 budget\n");
        if id % 4 == 0 {
            out.push_str("- note (2026-01-15, alice): initial triage note for benchmark task\n");
        }
        if described && status == "done" {
            out.push_str("- note (2026-02-01, alice): done — checked by the benchmark run\n");
        }
    }
    out
}

/// Creates a temporary project with `TODO.md` = `body`; returns the temporary folder and the
/// `home` and `work` folders inside it.
pub fn project_with(body: &str) -> (TempDir, PathBuf, PathBuf) {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let work = tmp.path().join("work");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&work).unwrap();
    fs::write(work.join("TODO.md"), body.as_bytes()).unwrap();
    (tmp, home, work)
}
