//! `todo report --html --all` (T-094; R-REPORT-2, R-LOCK-5, TEST-8): one page for every registered
//! project. The projects are invented, registered with `todo project add` in a temporary folder, and
//! the register is a file in that folder (`TODO_REGISTER`), never the user's own.

mod common;
#[path = "support/report_all.rs"]
mod report_all_support;

use common::{FIXTURE_MARKER, stderr_text, stdout_text};
use report_all_support::{
    World, box_of, default_html, default_page, report_all, todo_in, two_projects, world,
};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// The project page of the project at place `n` in the register, written beside the all-projects page.
fn project_page(world: &World, n: usize) -> String {
    let path = world
        .per_user
        .join("report-all-pages")
        .join(format!("project-{n}.html"));
    fs::read_to_string(&path).expect("the project's page")
}

/// The paths of the registered projects, in register order, as the register stores them.
fn registered_paths(world: &World) -> Vec<String> {
    let text = fs::read_to_string(&world.register).expect("the register");
    let json: Value = serde_json::from_str(&text).expect("register JSON");
    json["projects"]
        .as_array()
        .expect("projects")
        .iter()
        .map(|p| p["path"].as_str().expect("path").to_string())
        .collect()
}

/// Every file under `root`, with its bytes, so a test can see what a command left behind.
fn snapshot(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).expect("read folder") {
            let path = entry.expect("entry").path();
            if path.is_dir() {
                folders.push(path);
            } else {
                files.push((path.clone(), fs::read(&path).expect("read file")));
            }
        }
    }
    files.sort();
    files
}

#[test]
fn all_writes_one_page_next_to_the_register_and_leaves_the_projects_alone() {
    let (world, renderer, lamp) = two_projects();
    let before: Vec<Vec<u8>> = [&renderer, &lamp]
        .iter()
        .map(|file| fs::read(file).expect("read TODO.md"))
        .collect();
    let folders_before = snapshot(&world.root.join("renderer"));
    let lamp_before = snapshot(&world.root.join("lamp room"));

    let out = report_all(&world, &world.root, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    let printed = stdout_text(&out);
    assert_eq!(
        printed.trim_end(),
        default_page(&world).display().to_string()
    );
    assert!(default_page(&world).is_file());

    // Each TODO.md is as it was, and no state folder or other file appeared in a project.
    let after: Vec<Vec<u8>> = [&renderer, &lamp]
        .iter()
        .map(|file| fs::read(file).expect("read TODO.md"))
        .collect();
    assert_eq!(after, before);
    assert_eq!(snapshot(&world.root.join("renderer")), folders_before);
    assert_eq!(snapshot(&world.root.join("lamp room")), lamp_before);
    assert!(!world.root.join("renderer").join(".todo").exists());
    assert!(!world.root.join("lamp room").join(".todo").exists());
}

#[test]
fn the_page_shows_what_needs_the_owner_and_then_one_box_per_project() {
    let (world, _renderer, _lamp) = two_projects();
    assert_eq!(report_all(&world, &world.root, &[]).status.code(), Some(0));
    let html = default_html(&world);

    // The title, the count, what needs the owner (T-040 is an open question, and the claim of T-012
    // is stale), then the boxes.
    let order = [
        "<h1>All projects</h1>",
        "2 projects",
        "Needs you (2)",
        "Which format for the scene files?",
        "C shader",
        "<h2>Projects</h2>",
    ];
    let mut at = 0;
    for part in order {
        let found = html[at..]
            .find(part)
            .unwrap_or_else(|| panic!("{part:?} is missing after byte {at}, or out of order"));
        at += found + part.len();
    }

    // The lamp room's newest note is 2026-11-17 and the renderer's 2026-11-16, so the lamp room's box
    // comes first.
    let lamp_box = box_of(&html, "lamp room");
    let renderer_box = box_of(&html, "renderer");
    assert!(
        html.find(&lamp_box) < html.find(&renderer_box),
        "the lamp room, changed last, comes first"
    );
}

#[test]
fn a_box_counts_the_tasks_of_its_project() {
    let (world, _renderer, _lamp) = two_projects();
    assert_eq!(report_all(&world, &world.root, &[]).status.code(), Some(0));
    let html = default_html(&world);

    // Milestones and questions are not tasks; the cancelled task is listed apart from the count.
    let renderer = box_of(&html, "renderer");
    for part in [
        "<b>2 of 5</b> tasks done",
        "1 in progress",
        "1 waiting",
        "1 to do",
        "1 cancelled",
        "2 things need you",
    ] {
        assert!(
            renderer.contains(part),
            "{part:?} is missing from {renderer}"
        );
    }

    let lamp = box_of(&html, "lamp room");
    assert!(lamp.contains("<b>0 of 2</b> tasks done"), "{lamp}");
    assert!(lamp.contains("Nothing done in the last 7 days"), "{lamp}");
    assert!(!lamp.contains("need you"), "{lamp}");
}

#[test]
fn each_name_links_to_the_page_of_its_project() {
    let (world, _renderer, _lamp) = two_projects();
    assert_eq!(report_all(&world, &world.root, &[]).status.code(), Some(0));
    let html = default_html(&world);

    assert!(box_of(&html, "renderer").contains("href=\"report-all-pages/project-1.html\""));
    assert!(box_of(&html, "lamp room").contains("href=\"report-all-pages/project-2.html\""));

    let renderer_page = project_page(&world, 1);
    assert!(renderer_page.contains("<h1>Renderer</h1>"));
    assert!(renderer_page.contains("id=\"tree\""));
    let lamp_page = project_page(&world, 2);
    assert!(lamp_page.contains("<h1>Lamp room</h1>"));
}

#[test]
fn a_project_that_is_gone_shows_its_problem_and_the_others_their_lists() {
    let (world, renderer, _lamp) = two_projects();
    fs::remove_file(&renderer).expect("remove the renderer's TODO.md");

    let out = report_all(&world, &world.root, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    let html = default_html(&world);

    let renderer_box = box_of(&html, "renderer");
    assert!(renderer_box.contains("project problem"), "{renderer_box}");
    assert!(
        renderer_box.contains("This project cannot be shown:"),
        "{renderer_box}"
    );
    assert!(renderer_box.contains("TODO.md not found"), "{renderer_box}");
    assert!(!renderer_box.contains("<a "), "{renderer_box}");
    // Problems come last, after the box of the other project.
    let lamp_box = box_of(&html, "lamp room");
    assert!(html.find(&lamp_box) < html.find(&renderer_box));
    assert!(
        !world
            .per_user
            .join("report-all-pages")
            .join("project-1.html")
            .exists()
    );
    assert!(
        world
            .per_user
            .join("report-all-pages")
            .join("project-2.html")
            .exists()
    );

    // The other project is shown in full.
    assert!(lamp_box.contains("<b>0 of 2</b> tasks done"), "{lamp_box}");
}

#[test]
fn a_project_in_a_newer_format_shows_tool_too_old_and_the_others_still_show() {
    let (world, renderer, _lamp) = two_projects();
    let newer = format!("{FIXTURE_MARKER}\n<!-- todo-format: 99 -->\n# Renderer\n\n## Tasks\n");
    fs::write(&renderer, newer).expect("write the newer file");

    let out = report_all(&world, &world.root, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    let html = default_html(&world);
    let renderer_box = box_of(&html, "renderer");
    assert!(renderer_box.contains("project problem"), "{renderer_box}");
    assert!(
        renderer_box.contains("This project cannot be shown:"),
        "{renderer_box}"
    );
    assert!(!renderer_box.contains("<a "), "{renderer_box}");
    // Problems come last, after the box of the other project.
    let lamp_box = box_of(&html, "lamp room");
    assert!(html.find(&lamp_box) < html.find(&renderer_box));
    assert!(
        !world
            .per_user
            .join("report-all-pages")
            .join("project-1.html")
            .exists()
    );
    assert!(
        world
            .per_user
            .join("report-all-pages")
            .join("project-2.html")
            .exists()
    );
}

#[test]
fn a_project_that_is_not_utf8_shows_its_problem() {
    let (world, renderer, _lamp) = two_projects();
    let mut bytes = FIXTURE_MARKER.as_bytes().to_vec();
    bytes.extend_from_slice(b"\n# Renderer\n\xff\xfe broken\n");
    fs::write(&renderer, bytes).expect("write the broken file");

    let out = report_all(&world, &world.root, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    let html = default_html(&world);
    let renderer_box = box_of(&html, "renderer");
    assert!(renderer_box.contains("project problem"), "{renderer_box}");
    assert!(
        renderer_box.contains("This project cannot be shown:"),
        "{renderer_box}"
    );
    assert!(!renderer_box.contains("<a "), "{renderer_box}");
    let lamp_box = box_of(&html, "lamp room");
    assert!(html.find(&lamp_box) < html.find(&renderer_box));
    assert!(
        !world
            .per_user
            .join("report-all-pages")
            .join("project-1.html")
            .exists()
    );
    assert!(
        world
            .per_user
            .join("report-all-pages")
            .join("project-2.html")
            .exists()
    );
}

#[test]
fn a_file_that_blocks_all_writes_shows_its_problem_as_overview_does() {
    let (world, renderer, _lamp) = two_projects();
    let conflicted = format!(
        "{FIXTURE_MARKER}\n<!-- todo-format: 2 -->\n# Renderer\n\n## Tasks\n\n\
### T-001 · Conflicted task\n<<<<<<< HEAD\n- status: open\n=======\n- status: claimed\n>>>>>>> feature\n"
    );
    fs::write(&renderer, conflicted).expect("write the conflicted file");

    let out = report_all(&world, &world.root, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    let html = default_html(&world);
    let renderer_box = box_of(&html, "renderer");
    assert!(renderer_box.contains("project problem"), "{renderer_box}");
    assert!(
        renderer_box.contains("This project cannot be shown:"),
        "{renderer_box}"
    );
    assert!(!renderer_box.contains("<a "), "{renderer_box}");
    assert!(!html.contains("Conflicted task"));
    let lamp_box = box_of(&html, "lamp room");
    assert!(html.find(&lamp_box) < html.find(&renderer_box));
    assert!(
        !world
            .per_user
            .join("report-all-pages")
            .join("project-1.html")
            .exists()
    );
    assert!(
        world
            .per_user
            .join("report-all-pages")
            .join("project-2.html")
            .exists()
    );

    // The overview of the same register refuses the same file the same way.
    let overview = todo_in(&world, &world.root, &["overview"]);
    assert_eq!(
        overview.status.code(),
        Some(0),
        "{}",
        stderr_text(&overview)
    );
    assert!(stdout_text(&overview).contains("problem:"));
}

#[test]
fn a_warning_about_a_file_is_printed_with_its_path_and_its_lists_are_shown() {
    let (world, _renderer, _lamp) = two_projects();
    // T-001 is in the renderer's archive as well: a warning, not a reason to leave the lists out.
    let archive = format!(
        "{FIXTURE_MARKER}\n<!-- todo-format: 2 -->\n# Renderer\n\n## Archive\n\n\
### T-001 · Setup\n- status: done\n- owner: —\n"
    );
    fs::write(world.root.join("renderer").join("TODO-archive.md"), archive).expect("archive");

    let out = report_all(&world, &world.root, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    let html = default_html(&world);
    // Both boxes are shown, with their lists.
    assert!(box_of(&html, "renderer").contains("<b>2 of 5</b> tasks done"));
    assert!(box_of(&html, "lamp room").contains("<b>0 of 2</b> tasks done"));
    // The warning is printed on standard error with the path of the file it is about.
    let err = stderr_text(&out);
    let path = &registered_paths(&world)[0];
    assert!(err.contains(path.as_str()), "{err}");
}

#[test]
fn an_empty_or_missing_register_gives_a_page_that_says_how_to_register_in_words() {
    let world = world();
    // Missing register: the page is still written, next to where the register would be.
    let out = report_all(&world, &world.root, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    assert!(
        !world.register.exists(),
        "the report must not create the register"
    );
    let html = default_html(&world);
    assert!(html.contains("No project is registered yet."));
    assert!(html.contains("ask an agent working in that folder to register the project"));
    assert!(!html.contains("todo project"), "no copy-ready command");
    assert!(!html.contains("<code"));
    assert!(
        !html.contains("<li class=\"project"),
        "no box without a project"
    );

    // An empty register gives the same page.
    fs::create_dir_all(&world.per_user).expect("create the folder");
    fs::write(&world.register, "{\"format\": 1, \"projects\": []}\n").expect("write the register");
    let out = report_all(&world, &world.root, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    assert!(default_html(&world).contains("No project is registered yet."));
    assert!(
        !world.per_user.join("report-all-pages").exists(),
        "no pages folder without a project page"
    );
}
