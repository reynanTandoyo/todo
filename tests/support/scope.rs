//! Helpers for the tests of file scopes: task blocks with the `files` field.
#![allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use crate::common::run_todo;
use chrono::Local;
use std::process::Output;

pub const MARKER: &str = "<!-- TEST FIXTURE: invented data, not a real task list -->";

/// A claim time of now, written as `todo claim` writes it (R-IO-6): the claim is fresh.
pub fn fresh_claim() -> String {
    Local::now().format("%Y-%m-%dT%H:%M%:z").to_string()
}

/// One task block. `owner` is `—` for an open task. `claimed` and `files` are written when given.
pub fn block(
    id: u32,
    title: &str,
    status: &str,
    owner: &str,
    priority: &str,
    claimed: Option<&str>,
    files: Option<&str>,
) -> String {
    // Every task has a level (R-LEVEL-1): `next` hands out only leveled tasks, and these tests are
    // about files, not levels.
    let mut text = format!(
        "### T-{id:03} · {title}\n- status: {status}\n- owner: {owner}\n- priority: {priority} · difficulty: 2\n"
    );
    if let Some(claimed) = claimed {
        text.push_str(&format!("- claimed: {claimed}\n"));
    }
    if let Some(files) = files {
        text.push_str(&format!("- files: {files}\n"));
    }
    text.push('\n');
    text
}

/// A TODO.md with the marker, one section and the given task blocks.
pub fn body(blocks: &[String]) -> String {
    format!("{MARKER}\n## Queue\n\n{}", blocks.concat())
}

/// Runs `todo` with `args` in the project of `home` and `work`.
pub fn run(home: &std::path::Path, work: &std::path::Path, args: &[&str]) -> Output {
    run_todo(home, work, args, &[]).expect("run todo")
}
