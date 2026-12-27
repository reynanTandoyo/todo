//! Helpers for the tests of ideas.
#![allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use crate::common::{clean_todo_command, parse_json, read_text};
use serde_json::Value;
use std::fs;
use std::process::Output;
use tempfile::TempDir;

/// Fixed clock for note dates (`TODO_TEST_NOW`, honoured in test builds).
pub const NOW: &str = "2026-11-18T10:00:00+01:00";

/// A project folder with its own home folder, so no test reads the developer's settings.
pub struct Project {
    pub dir: TempDir,
    pub home: TempDir,
}

impl Project {
    pub fn new(todo_md: &str) -> Self {
        let dir = TempDir::new().expect("tempdir");
        let home = TempDir::new().expect("tempdir");
        fs::write(dir.path().join("TODO.md"), todo_md).expect("write TODO.md");
        Self { dir, home }
    }

    pub fn with_config(self, toml: &str) -> Self {
        fs::write(self.dir.path().join("todo.toml"), toml).expect("write todo.toml");
        self
    }

    /// `TODO.md` as it is on disk now.
    pub fn text(&self) -> String {
        read_text(&self.dir.path().join("TODO.md"))
    }

    /// Runs `todo --agent <agent> <args>` in the project folder; an empty `agent` passes no agent.
    pub fn run(&self, agent: &str, args: &[&str]) -> Output {
        let mut all = Vec::new();
        if !agent.is_empty() {
            all.extend(["--agent", agent]);
        }
        all.extend_from_slice(args);
        clean_todo_command(self.home.path(), self.dir.path())
            .env("TODO_TEST_NOW", NOW)
            .args(&all)
            .output()
            .expect("run todo")
    }

    /// Runs `todo --json --agent <agent> <args>` and returns the exit code and the parsed output.
    pub fn run_json(&self, agent: &str, args: &[&str]) -> (Option<i32>, Value) {
        let mut all = vec!["--json"];
        all.extend_from_slice(args);
        let out = self.run(agent, &all);
        let json = parse_json(&out.stdout);
        (out.status.code(), json)
    }
}

/// The error code of a failed `--json` command.
pub fn error_code(json: &Value) -> &str {
    json["error"]["code"].as_str().unwrap_or("")
}

pub const HEADER: &str = "\
<!-- TEST FIXTURE: invented data, not a real task list -->
<!-- todo-format: 1 -->
# Renderer fixture
";

/// One open task in `## Work`, nothing else.
pub fn work_only() -> String {
    format!(
        "{HEADER}
## Work

### T-001 · Draw the test scene
- status: open
- owner: —
- priority: P1 · difficulty: 2
- type: feature
- note (2026-11-15, planner): added
"
    )
}

/// The work of `work_only` plus an idea in `## Ideas`, written as `type: idea` with no priority.
pub fn with_idea(idea_block: &str) -> String {
    format!("{}\n## Ideas\n\n{idea_block}", work_only())
}

pub const PLAIN_IDEA: &str = "\
### T-002 · Cache parsed files
- status: open
- owner: —
- type: idea
- note (2026-11-15, planner): added
";
