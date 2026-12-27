//! Helpers for the tests of `todo report --html --all`: two invented projects and their register.
#![allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use crate::common::{FIXTURE_MARKER, clean_todo_command, stderr_text};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;
use tempfile::TempDir;

/// The clock every test runs with, so the page does not depend on the day.
pub const NOW: &str = "2026-11-19T10:00:00+01:00";

/// A healthy project with every kind of entry: tasks in each status, a milestone with a task that
/// is nested below another one, a done milestone, a dropped milestone, a blocked task whose latest
/// reason differs from an earlier one, a dropped task and an open question about a milestone.
pub fn renderer_body() -> String {
    format!(
        "{FIXTURE_MARKER}
<!-- todo-format: 2 -->
# Renderer

## Tasks

### T-001 · Setup
- status: done
- owner: —
- priority: P1 · area: docs
- milestone: T-010

### T-010 · Develop the renderer
- status: open
- owner: —
- priority: P1 · type: milestone
- goal: the test scene renders

### T-011 · Lighting
- status: open
- owner: —
- priority: P1 · type: milestone
- milestone: T-010
- goal: point lights match the reference images

### T-012 · C shader
- status: claimed
- owner: alice
- claimed: 2020-01-01T00:00+00:00
- priority: P1 · area: gpu
- milestone: T-011

### T-013 · Compute pass
- status: blocked
- owner: —
- priority: P2 · area: gpu
- note (2026-11-15, planner): blocked — waiting for the key
- note (2026-11-16, planner): blocked — waiting for the vendor driver

### T-014 · Ship lighting
- status: open
- owner: —
- priority: P2 · area: docs

### T-015 · Old idea
- status: dropped
- owner: —
- priority: P3
- note (2026-11-16, planner): dropped — superseded by T-012

### T-020 · Audio
- status: done
- owner: —
- priority: P2 · type: milestone
- goal: sound plays with the scene

### T-021 · Mix the sound
- status: done
- owner: —
- priority: P2
- milestone: T-020

### T-030 · Old plan
- status: dropped
- owner: —
- priority: P3 · type: milestone
- goal: abandoned

### T-040 · Which format for the scene files?
- status: open
- owner: —
- priority: P2 · type: question
- about: T-011
"
    )
}

/// A small project with a milestone that has no task below it yet and one blocked task.
pub fn lamp_body() -> String {
    format!(
        "{FIXTURE_MARKER}
<!-- todo-format: 2 -->
# Lamp room

## Tasks

### T-010 · Light the room
- status: open
- owner: —
- priority: P1 · type: milestone
- goal: the lamp lights the room

### T-001 · Trim the wick
- status: open
- owner: —
- priority: P1 · area: ui
- milestone: T-010

### T-002 · Polish the glass
- status: blocked
- owner: —
- priority: P2 · area: ui
- note (2026-11-17, bob): blocked — waiting for the glass supplier

### T-020 · Brass base
- status: open
- owner: —
- priority: P2 · type: milestone
- goal: the base is polished
"
    )
}

/// A project with the test's own state folder and files, and the register it is listed in.
pub struct World {
    pub _tmp: TempDir,
    pub home: PathBuf,
    /// The per-user folder that holds the register and the default page.
    pub per_user: PathBuf,
    pub register: PathBuf,
    pub root: PathBuf,
}

pub fn world() -> World {
    let tmp = TempDir::new().expect("tempdir");
    let root = tmp.path().to_path_buf();
    let home = root.join("home");
    fs::create_dir_all(&home).expect("create home");
    let per_user = root.join("per user");
    World {
        _tmp: tmp,
        home,
        register: per_user.join("projects.json"),
        per_user,
        root,
    }
}

/// `todo args` run in `dir` with the register of `world` and the fixed clock.
pub fn todo_in(world: &World, dir: &Path, args: &[&str]) -> Output {
    clean_todo_command(&world.home, dir)
        .env("TODO_REGISTER", &world.register)
        .env("TODO_TEST_NOW", NOW)
        .args(args)
        .output()
        .expect("run todo")
}

/// Creates `<root>/<name>/TODO.md` with `body` and returns the file.
pub fn project_file(world: &World, name: &str, body: &str) -> PathBuf {
    let dir = world.root.join(name);
    fs::create_dir_all(&dir).expect("create project folder");
    let file = dir.join("TODO.md");
    fs::write(&file, body).expect("write TODO.md");
    file
}

/// Registers the project in `file` under `name`, by `todo project add` run in its folder.
pub fn register(world: &World, file: &Path, name: &str) {
    let folder = file.parent().expect("folder");
    let out = todo_in(world, folder, &["project", "add", "--name", name]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
}

/// Runs `todo report --html --all` with `extra` options from `dir`.
pub fn report_all(world: &World, dir: &Path, extra: &[&str]) -> Output {
    let mut args = vec!["report", "--html", "--all"];
    args.extend_from_slice(extra);
    todo_in(world, dir, &args)
}

/// The default page, `report-all.html` next to the register.
pub fn default_page(world: &World) -> PathBuf {
    world.per_user.join("report-all.html")
}

/// Reads the default page after a successful report.
pub fn default_html(world: &World) -> String {
    fs::read_to_string(default_page(world)).expect("the default page")
}

/// The box of the project named `name` on the all-projects page: from the last `<li class="project`
/// before the name, which sits inside `<span class="name">`, up to the next `</li>`.
pub fn box_of(html: &str, name: &str) -> String {
    let marker = "<span class=\"name\">";
    let at = html
        .match_indices(name)
        .map(|(i, _)| i)
        .find(|&i| {
            html[..i]
                .rfind(marker)
                .is_some_and(|open| !html[open..i].contains("</span>"))
        })
        .unwrap_or_else(|| panic!("no box for {name}"));
    let start = html[..at]
        .rfind("<li class=\"project")
        .expect("the box starts");
    let end = at + html[at..].find("</li>").expect("the box ends") + "</li>".len();
    html[start..end].to_string()
}

/// A world with the two invented projects registered: the renderer first, the lamp room second.
pub fn two_projects() -> (World, PathBuf, PathBuf) {
    let world = world();
    let renderer = project_file(&world, "renderer", &renderer_body());
    let lamp = project_file(&world, "lamp room", &lamp_body());
    register(&world, &renderer, "renderer");
    register(&world, &lamp, "lamp room");
    (world, renderer, lamp)
}
