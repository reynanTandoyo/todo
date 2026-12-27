//! Helpers for the tests of `todo report --html`: they write the page of an invented project and read it.
#![allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use crate::common::{fixture, run_todo, setup_fixture_proj, stderr_text, write_toml};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use tempfile::TempDir;

pub const FIXTURE_MARKER: &str = "<!-- TEST FIXTURE: invented data, not a real task list -->\n";

/// The clock every test runs with, so the page and its claim ages do not depend on the day.
pub const NOW: &str = "2026-11-19T10:00:00+01:00";

/// The `description` of the fixture project (`todo.toml`, R-CFG-2).
pub const DESCRIPTION: &str = "Plans the lanterns for the club hall from a sky map.";

/// Runs `todo report --html` with `extra` options in the project, with the fixed clock.
pub fn report(home: &Path, work: &Path, extra: &[&str]) -> Output {
    let mut args = vec!["report", "--html"];
    args.extend_from_slice(extra);
    run_todo(home, work, &args, &[("TODO_TEST_NOW", NOW)]).unwrap()
}

/// The page `todo report --html` writes by default: `report.html` in the state folder.
pub fn default_page(work: &Path) -> PathBuf {
    work.join(".todo").join("report.html")
}

/// Reads the default page after a successful report.
pub fn default_html(work: &Path) -> String {
    fs::read_to_string(default_page(work)).unwrap()
}

/// Writes the invented page fixture `report_page.md` (with its archive and a description) into a
/// new project, runs the report with the fixed clock, and returns the project folder and the page.
pub fn fixture_report(tmp: &TempDir) -> (PathBuf, String) {
    let (home, work, _todo) = setup_fixture_proj(tmp, "report_page.md");
    fs::write(
        work.join("TODO-archive.md"),
        fixture("report_page_archive.md"),
    )
    .unwrap();
    write_toml(&work, &format!("description = \"{DESCRIPTION}\"\n"));
    let out = report(&home, &work, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    let html = default_html(&work);
    (work, html)
}

/// The part of `html` from the heading `heading` (the text inside `<h2>`) to the next `<h2>`, or to
/// the end of the page.
pub fn section<'a>(html: &'a str, heading: &str) -> &'a str {
    let start = html
        .find(&format!("<h2>{heading}"))
        .unwrap_or_else(|| panic!("no section {heading:?}"));
    let rest = &html[start..];
    let end = rest[4..].find("<h2>").map_or(rest.len(), |at| at + 4);
    &rest[..end]
}

/// The position of each text in `texts` in `haystack`, in order: each must be there and come after
/// the one before it.
pub fn in_order(haystack: &str, texts: &[&str]) {
    let mut last = 0;
    for text in texts {
        let at = haystack[last..]
            .find(text)
            .unwrap_or_else(|| panic!("{text:?} is missing or out of order"));
        last += at + text.len();
    }
}
