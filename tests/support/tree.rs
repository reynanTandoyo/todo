//! Helpers for the tests of the milestone tree: an invented tree and runners for `todo`.
#![allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use crate::common::{parse_json, run_todo, setup_proj};
use serde_json::Value;
use std::path::PathBuf;
use std::process::Output;
use tempfile::TempDir;

pub const FIXTURE: &str = "<!-- TEST FIXTURE: invented data, not a real task list -->\n";

/// Milestone T-001 holds the milestone T-002, the open task T-004, and the question T-008 about it.
/// T-002 holds the done task T-003 and the dropped task T-005. T-006 is a top-level claimed task;
/// T-007 is a done top-level task; T-009 is an idea.
pub fn tree_fixture() -> String {
    format!(
        "{FIXTURE}## Now\n\n\
### T-001 · Develop the renderer\n\
- status: open\n\
- owner: —\n\
- priority: P1 · type: milestone\n\
- goal: the test scene renders with lighting at 60 frames per second\n\n\
### T-002 · Lighting\n\
- status: open\n\
- owner: —\n\
- priority: P1 · type: milestone\n\
- milestone: T-001\n\
- goal: point and directional lights match the reference images\n\n\
### T-003 · C shader\n\
- status: done\n\
- owner: —\n\
- priority: P1 · type: feature · area: cli\n\
- milestone: T-002\n\n\
### T-004 · GPU compiler\n\
- status: open\n\
- owner: —\n\
- priority: P2 · difficulty: hard · area: gpu\n\
- milestone: T-001\n\n\
### T-005 · Old shader\n\
- status: dropped\n\
- owner: —\n\
- priority: P2\n\
- milestone: T-002\n\n\
### T-006 · Write the docs\n\
- status: claimed\n\
- owner: alice\n\
- priority: P2 · area: docs\n\
- claimed: 2026-11-15T18:00+01:00\n\n\
### T-007 · Done loose task\n\
- status: done\n\
- owner: —\n\
- priority: P3\n\n\
### T-008 · Renderer question\n\
- status: open\n\
- owner: —\n\
- priority: P2 · type: question\n\
- about: T-001\n\n\
### T-009 · Try a new idea\n\
- status: open\n\
- owner: —\n\
- type: idea\n"
    )
}

pub struct Proj {
    pub _tmp: TempDir,
    pub home: PathBuf,
    pub work: PathBuf,
}

pub fn proj(body: &str) -> Proj {
    let tmp = TempDir::new().unwrap();
    let (home, work, _todo) = setup_proj(&tmp, body);
    Proj {
        _tmp: tmp,
        home,
        work,
    }
}

/// Runs `todo <args>` in the project.
pub fn run(p: &Proj, args: &[&str]) -> Output {
    run_todo(&p.home, &p.work, args, &[]).unwrap()
}

/// Runs `todo --json <args>` and returns the parsed envelope.
pub fn run_json(p: &Proj, args: &[&str]) -> Value {
    let mut all = vec!["--json"];
    all.extend_from_slice(args);
    let out = run(p, &all);
    assert!(
        out.status.success(),
        "{args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    parse_json(&out.stdout)["data"].clone()
}

/// The IDs of the `tasks` in a `list --json` result, in order.
pub fn listed_ids(data: &Value) -> Vec<String> {
    data["tasks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["id"].as_str().unwrap().to_string())
        .collect()
}

/// Asserts that `args` is refused with exit 1 and `code`, in `--json` mode.
pub fn assert_refused(p: &Proj, args: &[&str], code: &str) {
    let mut all = vec!["--json"];
    all.extend_from_slice(args);
    let out = run(p, &all);
    assert_eq!(out.status.code(), Some(1), "{args:?} should be refused");
    assert_eq!(
        parse_json(&out.stdout)["error"]["code"].as_str(),
        Some(code),
        "{args:?} error code"
    );
}
