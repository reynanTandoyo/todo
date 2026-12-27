//! Helpers for the tests of ready tasks in a milestone tree.
#![allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use crate::common::{run_todo, setup_proj};
use std::path::PathBuf;
use std::process::Output;
use tempfile::TempDir;

/// Fixed clock for note dates and claim age (`TODO_TEST_NOW`, test-hooks feature).
pub const NOW: &str = "2026-11-18T10:00:00+01:00";

pub const FIXTURE: &str = "<!-- TEST FIXTURE: invented data, not a real task list -->\n";

/// One entry as a `###` block. Milestones get `type: milestone`; `parent` writes the `milestone`
/// field; `extra` is appended verbatim (goal, depends, owner, claimed, notes).
pub fn entry(
    id: &str,
    title: &str,
    milestone: bool,
    priority: &str,
    status: &str,
    parent: Option<&str>,
    extra: &str,
) -> String {
    let mut s = format!("### {id} · {title}\n- status: {status}\n");
    if milestone {
        s.push_str(&format!("- priority: {priority} · type: milestone\n"));
    } else {
        // Every task has a level (R-LEVEL-1); `next` and `list --ready` hand out only leveled tasks.
        s.push_str(&format!("- priority: {priority} · difficulty: 2\n"));
    }
    if let Some(p) = parent {
        s.push_str(&format!("- milestone: {p}\n"));
    }
    s.push_str(extra);
    s.push('\n');
    s
}

/// The whole file: the fixture header, one section, and the entries in the given order.
pub fn body(entries: &[String]) -> String {
    let mut s = format!("{FIXTURE}## Now\n\n");
    for e in entries {
        s.push_str(e);
        s.push('\n');
    }
    s
}

pub struct Proj {
    pub _tmp: TempDir,
    pub home: PathBuf,
    pub work: PathBuf,
}

pub fn proj(text: &str) -> Proj {
    let tmp = TempDir::new().unwrap();
    let (home, work, _todo) = setup_proj(&tmp, text);
    Proj {
        _tmp: tmp,
        home,
        work,
    }
}

/// Runs `todo <args>` with the fixed clock.
pub fn run(p: &Proj, args: &[&str]) -> Output {
    run_todo(&p.home, &p.work, args, &[("TODO_TEST_NOW", NOW)]).unwrap()
}

/// Runs `todo --json <args>` with the fixed clock.
pub fn run_json(p: &Proj, args: &[&str]) -> Output {
    let mut all = vec!["--json"];
    all.extend_from_slice(args);
    run(p, &all)
}

/// Runs `args` and asserts exit code 0; returns the output.
pub fn ok(p: &Proj, args: &[&str]) -> Output {
    let out = run(p, args);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    out
}
