//! Helpers for the tests of `todo split`.
#![allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use crate::common::{parse_json, run_todo, setup_proj, stdout_text};
use std::fs;
use std::path::PathBuf;
use std::process::Output;
use tempfile::TempDir;

/// Fixed clock for note dates (`TODO_TEST_NOW`, test-hooks feature).
pub const NOW: &str = "2026-11-18T10:00:00+01:00";

pub const MARKER: &str = "<!-- TEST FIXTURE: invented data, not a real task list -->";

/// A TODO.md in the current format with the running tool stamp, and `body` under `## Now`.
pub fn doc(body: &str) -> String {
    format!(
        "{MARKER}\n<!-- todo-format: 3 -->\n<!-- todo-tool: {} -->\n\n## Now\n\n{body}",
        env!("CARGO_PKG_VERSION")
    )
}

/// T-001, the task to split, with every field a task can carry; T-002 waits for it.
pub const TO_SPLIT: &str = r#"### T-001 · Render the scene
- status: open
- owner: —
- priority: P1 · difficulty: 4 · type: feature · area: cli
- why: the scene shows on screen
- files: src/render/*.rs
- read: docs/render.md
- steps:
  1. draw the floor
  2. draw the cube
- verify: cargo test render
- final: keep the renderer whole
- attempts: 1
- verified: 2026-11-15
- accept: the test scene renders with lighting
- note (2026-11-15, planner): added

### T-002 · Lighting
- status: open
- owner: —
- priority: P1 · difficulty: 3
- depends: T-001
- note (2026-11-15, planner): added
"#;

/// Two children: the second depends on the first by `@ref`.
pub const CHILDREN: &str = r#"{"title":"Draw the floor","priority":"P1","difficulty":"2","ref":"floor"}
{"title":"Light the cube","priority":"P2","difficulty":"3","depends":"@floor","why":"the cube needs light"}
"#;

pub struct Proj {
    pub _tmp: TempDir,
    pub home: PathBuf,
    pub work: PathBuf,
}

pub fn proj(body: &str) -> Proj {
    let tmp = TempDir::new().unwrap();
    let (home, work, _todo) = setup_proj(&tmp, &doc(body));
    Proj {
        _tmp: tmp,
        home,
        work,
    }
}

/// Writes `content` as `name` in the project folder and returns its file name.
pub fn write_file(p: &Proj, name: &str, content: &str) -> String {
    fs::write(p.work.join(name), content).unwrap();
    name.to_string()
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

/// The ID a probe `add` would get, read from its text output.
pub fn next_add_id_text(p: &Proj) -> String {
    let out = assert_ok(
        p,
        &[
            "add",
            "--title",
            "Probe task",
            "--priority",
            "P3",
            "--difficulty",
            "1",
            "--agent",
            "planner",
        ],
    );
    stdout_text(&out).split(':').next().unwrap().to_string()
}
