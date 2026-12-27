//! Helpers for the tests of milestones: an invented milestone tree and runners for `todo`.
#![allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use crate::common::{parse_json, run_todo, setup_proj};
use std::fs;
use std::path::PathBuf;
use std::process::Output;
use tempfile::TempDir;

/// Fixed clock for note dates (`TODO_TEST_NOW`, test-hooks feature).
pub const NOW: &str = "2026-11-18T10:00:00+01:00";

pub const FIXTURE: &str = "<!-- TEST FIXTURE: invented data, not a real task list -->\n";

/// A three-level tree: the milestone T-001 holds the milestone T-002 and the task T-004; T-002
/// holds the task T-003.
pub fn tree() -> String {
    format!(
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
- goal: point and directional lights match the reference images\n\
- note (2026-11-15, planner): added\n\n\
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

/// The stable error code of a refused `--json` command.
pub fn error_code(out: &Output) -> String {
    parse_json(&out.stdout)["error"]["code"]
        .as_str()
        .unwrap()
        .to_string()
}

/// Asserts that `args` is refused with exit 1 and `code`, and that `TODO.md` is byte-identical.
pub fn assert_refused(p: &Proj, args: &[&str], code: &str) -> Output {
    let before = fs::read(p.work.join("TODO.md")).unwrap();
    let out = run_json(p, args);
    assert_eq!(out.status.code(), Some(1), "exit code for {args:?}");
    assert_eq!(error_code(&out), code, "error code for {args:?}");
    let after = fs::read(p.work.join("TODO.md")).unwrap();
    assert_eq!(before, after, "TODO.md changed by refused {args:?}");
    out
}

/// The file after a successful write. These fixtures have no format line, so the first write migrates
/// them (format.md §18): the format line goes first, then the running tool stamp (R-VER-1).
pub fn stamped(text: &str) -> String {
    format!(
        "<!-- todo-format: 3 -->\n<!-- todo-tool: {} -->\n{text}",
        env!("CARGO_PKG_VERSION")
    )
}

/// Asserts that `args` succeeds in text mode and returns the output.
pub fn assert_ok(p: &Proj, args: &[&str]) -> Output {
    let out = run(p, args);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    out
}
