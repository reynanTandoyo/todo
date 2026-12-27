//! Helpers for the tests of the commit scope check: a project with one task and its repository.
#![allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use crate::common::{run_todo, setup_proj};
use crate::git_support::{first_commit, write};
use std::path::{Path, PathBuf};
use std::process::Output;
use tempfile::TempDir;

pub const MARKER: &str = "<!-- TEST FIXTURE: invented data, not a real task list -->";

/// The clock of the notes that `done` writes.
pub const NOW: &str = "2026-11-15T14:30:00+01:00";

/// The format line of the fixtures: format 3, the current one (`docs/format.md` §18).
pub const FORMAT_LINE: &str = "<!-- todo-format: 3 -->";

/// A TODO.md with one open task, T-001, at the level `difficulty` (`1` to `5`, R-LEVEL-1), naming
/// `files` when given.
pub fn body(difficulty: &str, files: Option<&str>) -> String {
    let mut text = format!(
        "{MARKER}\n{FORMAT_LINE}\n## Queue\n\n### T-001 · Scoped task\n- status: open\n- owner: —\n- priority: P1\n- difficulty: {difficulty}\n"
    );
    if let Some(files) = files {
        text.push_str(&format!("- files: {files}\n"));
    }
    text
}

pub struct Proj {
    pub _tmp: TempDir,
    pub home: PathBuf,
    pub work: PathBuf,
    pub todo: PathBuf,
}

/// A project folder whose TODO.md holds T-001 at `difficulty`, naming `files` when given. No git yet.
pub fn project(difficulty: &str, files: Option<&str>) -> Proj {
    let tmp = TempDir::new().expect("tempdir");
    let (home, work, todo) = setup_proj(&tmp, &body(difficulty, files));
    Proj {
        _tmp: tmp,
        home,
        work,
        todo,
    }
}

/// Makes the project folder a repository whose first commit holds TODO.md and `src/a.rs`.
pub fn repo_with_first_commit(p: &Proj) {
    write(&p.work, "src/a.rs", "pub fn a() {}\n");
    first_commit(&p.work, &["TODO.md", "src/a.rs"], "T-001: start");
}

/// `todo --json done T-001 --agent alice` plus `extra`, run in `dir`, a folder of the project.
pub fn done_in(p: &Proj, dir: &Path, extra: &[&str]) -> Output {
    let mut args = vec!["--json", "done", "T-001", "--agent", "alice"];
    args.extend_from_slice(extra);
    run_todo(&p.home, dir, &args, &[("TODO_TEST_NOW", NOW)]).expect("run todo")
}

/// `todo --json done T-001 --agent alice` plus `extra`, run in the project folder.
pub fn done(p: &Proj, extra: &[&str]) -> Output {
    done_in(p, &p.work, extra)
}
