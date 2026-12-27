//! Helpers for the tests of `todo waves`: an invented task list and readers of its JSON.
#![allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use crate::common::{parse_json, run_todo, setup_proj, stderr_text, write_toml};
use serde_json::Value;
use std::path::Path;
use tempfile::TempDir;

/// The levels these tests use, set in `todo.toml` so that they do not depend on the default
/// difficulties. `1` is the lowest level, which needs complete detail.
pub const LEVELS: &str = "difficulties = [\"1\", \"2\", \"3\", \"4\", \"5\"]\n";

/// A task block of an invented task list: heading, then the given field lines.
pub fn task(id: &str, title: &str, fields: &str) -> String {
    format!("### {id} · {title}\n{fields}\n")
}

/// A task list with the format line and a heading; `body` holds the task blocks.
pub fn doc(body: &str) -> String {
    format!(
        "<!-- TEST FIXTURE: invented data, not a real task list -->\n\
         <!-- todo-format: 3 -->\n\
         # Waves fixture\n\n\
         ## Work\n\n{body}"
    )
}

/// Runs `todo waves --json` and returns the parsed envelope.
pub fn waves_json(home: &Path, work: &Path, args: &[&str]) -> Value {
    let mut all = vec!["waves", "--json"];
    all.extend_from_slice(args);
    let out = run_todo(home, work, &all, &[]).expect("run todo waves --json");
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    parse_json(&out.stdout)
}

/// Sets up a project whose `todo.toml` uses the test levels, with `body` as the task list.
pub fn project(tmp: &TempDir, body: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    let (home, work, _file) = setup_proj(tmp, &doc(body));
    write_toml(&work, LEVELS);
    (home, work)
}

/// The wave number of task `id`, or `None` when it is not placed.
pub fn wave_of(json: &Value, id: &str) -> Option<u64> {
    json["data"]["waves"]
        .as_array()
        .expect("waves")
        .iter()
        .find(|w| {
            w["lanes"]
                .as_array()
                .expect("lanes")
                .iter()
                .flat_map(|lane| lane.as_array().expect("lane"))
                .any(|t| t["id"] == id)
        })
        .map(|w| w["wave"].as_u64().expect("wave number"))
}

/// A task list that covers every kind of entry, for the snapshot and the text output.
pub const EVERYTHING: &str = "\
### T-001 · Parse the config file
- status: claimed
- owner: alice
- priority: P1
- difficulty: 1
- files: src/config.rs
- claimed: 2026-11-20T09:00+01:00
- why: the loader needs the parsed values
- accept: config tests pass
- steps:
  1. open the parser
  2. add the keys
- verify: cargo test config

### T-002 · Write the loader
- status: open
- priority: P1
- difficulty: 1
- files: src/config.rs, src/loader.rs
- depends: T-001
- why: the program reads the file
- accept: the loader tests pass
- steps:
  1. write the loader
- verify: cargo test loader

### T-003 · Document the keys
- status: open
- priority: P2
- difficulty: 2
- files: src/loader.rs, docs/config.md
- depends: T-001

### T-004 · Render the report
- status: open
- priority: P2
- difficulty: 1
- files: src/report/
- why: the report is a page
- accept: the page shows the counts
- steps:
  1. draw the table
- verify: cargo test report

### T-005 · Pick a colour theme
- status: open
- priority: P3

### T-006 · Wait for the API key
- status: blocked
- owner: —
- priority: P2
- note (2026-11-20, bob): blocked — waiting for the API key

### T-007 · Write the schema
- status: blocked
- owner: —
- priority: P1
- difficulty: 3
- note (2026-11-20, bob): stuck — the schema file does not exist

### T-008 · Wait for the key task
- status: open
- priority: P2
- difficulty: 3
- depends: T-006

### T-009 · Wait for an ID that is not there
- status: open
- priority: P2
- difficulty: 3
- depends: T-404

### T-010 · First of a cycle
- status: open
- priority: P2
- difficulty: 3
- depends: T-011

### T-011 · Second of a cycle
- status: open
- priority: P2
- difficulty: 3
- depends: T-010

### T-012 · Wait for the cycle
- status: open
- priority: P2
- difficulty: 3
- depends: T-011

### T-013 · Finished earlier
- status: done
- priority: P2
- difficulty: 3

### T-014 · Starts after a finished task
- status: open
- priority: P2
- difficulty: 3
- depends: T-013

### T-020 · Ship the report
- type: milestone
- status: open
- priority: P1
- goal: the report is shipped
- depends: T-001

### T-021 · Draw the page
- status: open
- priority: P1
- difficulty: 1
- milestone: T-020
- files: src/a.rs
- why: the page exists
- accept: the page is drawn
- steps:
  1. draw it
- verify: cargo test page

### T-030 · Old plan
- type: milestone
- status: blocked
- priority: P2
- goal: an old plan

### T-031 · Under the old plan
- status: open
- priority: P2
- difficulty: 3
- milestone: T-030

### T-040 · Should the report have a logo?
- type: question
- status: open
- priority: P2
";
