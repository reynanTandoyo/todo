//! CLI tests for where `todo report --html --all` writes its page, what it prints and what it leaves
//! alone. Every fixture is invented.

mod common;
#[path = "support/report_all.rs"]
mod report_all_support;

use common::{FIXTURE_MARKER, parse_json, stderr_text, stdout_text};
use report_all_support::{
    box_of, default_html, default_page, project_file, register, report_all, todo_in, two_projects,
    world,
};
use std::fs;
use std::fs::File;
use std::time::{Duration, Instant};

#[test]
fn out_writes_to_the_given_path_with_spaces_and_non_ascii_and_not_next_to_the_register() {
    let (world, _renderer, _lamp) = two_projects();
    let folder = world.root.join("Tâche finale");
    fs::create_dir_all(&folder).expect("create folder");
    let target = folder.join("Alle Projekte.html");

    let out = report_all(
        &world,
        &world.root,
        &["--out", target.to_str().expect("utf-8 path")],
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    assert_eq!(stdout_text(&out).trim_end(), target.display().to_string());
    let html = fs::read_to_string(&target).expect("the page");
    assert!(html.starts_with("<!doctype html>"));
    assert!(box_of(&html, "lamp room").contains("<b>0 of 2</b> tasks done"));
    // The page of each project sits in a folder named after the page, beside it, and the links say so.
    assert!(
        folder
            .join("Alle Projekte-pages")
            .join("project-1.html")
            .is_file()
    );
    assert!(html.contains("href=\"Alle%20Projekte-pages/project-1.html\""));
    assert!(!default_page(&world).exists());
}

#[test]
fn out_into_a_missing_folder_fails_and_writes_nothing() {
    let (world, _renderer, _lamp) = two_projects();
    let target = world.root.join("no such folder").join("all.html");

    let out = todo_in(
        &world,
        &world.root,
        &[
            "--json",
            "report",
            "--html",
            "--all",
            "--out",
            target.to_str().expect("utf-8 path"),
        ],
    );
    assert_ne!(out.status.code(), Some(0));
    let json = parse_json(&out.stdout);
    assert_eq!(json["ok"], false);
    assert_eq!(json["error"]["code"], "WRITE_FAILED");
    assert!(!target.exists());
}

#[test]
fn all_without_html_is_a_usage_error() {
    let (world, _renderer, _lamp) = two_projects();
    let out = todo_in(&world, &world.root, &["report", "--all"]);
    assert_eq!(out.status.code(), Some(2));
    assert!(
        stderr_text(&out).contains("--html"),
        "{}",
        stderr_text(&out)
    );
    assert!(!default_page(&world).exists());
}

#[test]
fn json_reports_the_path_the_size_and_whether_the_page_was_opened() {
    let (world, _renderer, _lamp) = two_projects();
    let out = todo_in(
        &world,
        &world.root,
        &["--json", "report", "--html", "--all"],
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["schema"], "todo.report.v1");
    assert_eq!(json["data"]["opened"], false);
    assert!(
        json["data"]["path"]
            .as_str()
            .expect("path")
            .ends_with("report-all.html")
    );
    assert_eq!(
        json["data"]["bytes"].as_u64().expect("bytes"),
        fs::metadata(default_page(&world)).expect("page").len()
    );
    assert!(
        json["data"]["pages_folder"]
            .as_str()
            .expect("pages_folder")
            .ends_with("report-all-pages")
    );

    // With an empty register no project can be shown, so there is no pages folder.
    let empty = self::world();
    fs::create_dir_all(&empty.per_user).expect("create the folder");
    fs::write(&empty.register, "{\"format\": 1, \"projects\": []}\n").expect("write the register");
    let out = todo_in(
        &empty,
        &empty.root,
        &["--json", "report", "--html", "--all"],
    );
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    assert!(parse_json(&out.stdout)["data"]["pages_folder"].is_null());
}

#[test]
fn all_works_from_a_folder_without_a_task_list_and_ignores_the_current_project() {
    let (world, _renderer, _lamp) = two_projects();
    let empty = world.root.join("nowhere");
    fs::create_dir_all(&empty).expect("create folder");
    let out = report_all(&world, &empty, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    assert!(box_of(&default_html(&world), "lamp room").contains("<b>0 of 2</b> tasks done"));
}

#[test]
fn all_takes_no_lock_even_while_the_register_lock_is_held() {
    let (world, _renderer, _lamp) = two_projects();
    let lock_path = world.per_user.join("projects.json.lock");
    let lock = File::options()
        .read(true)
        .write(true)
        .open(&lock_path)
        .expect("the register's lock file");
    lock.try_lock().expect("the test holds the register lock");

    let started = Instant::now();
    let out = report_all(&world, &world.root, &[]);
    let waited = started.elapsed();
    drop(lock);

    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    assert!(
        waited < Duration::from_secs(20),
        "waited {waited:?} for the lock"
    );
}

#[test]
fn the_text_of_every_project_is_escaped() {
    let world = world();
    let body = format!(
        "{FIXTURE_MARKER}\n<!-- todo-format: 2 -->\n# Harbour <i>lights</i>\n\n## Now\n\n\
### T-001 · <script>alert(\"x\")</script>\n- status: open\n- owner: —\n- priority: P1 · type: question\n"
    );
    let file = project_file(&world, "harbour", &body);
    register(&world, &file, "harbour <b>one</b>");
    assert_eq!(report_all(&world, &world.root, &[]).status.code(), Some(0));
    let html = default_html(&world);
    // The question is shown under Needs you, so its escaped title is on the page.
    assert!(html.contains("&lt;script&gt;alert(&quot;x&quot;)&lt;/script&gt;"));
    assert!(html.contains("harbour &lt;b&gt;one&lt;/b&gt;"));
    assert!(!html.contains("<script>alert"));
}

#[test]
fn the_page_loads_nothing_from_the_network() {
    let (world, _renderer, _lamp) = two_projects();
    assert_eq!(report_all(&world, &world.root, &[]).status.code(), Some(0));
    let html = default_html(&world);
    for banned in [
        "<link",
        "<img",
        "<iframe",
        "<object",
        "<embed",
        "<form",
        "<input",
        "<select",
        "<textarea",
        "@import",
        "url(",
        "src=",
        "http://",
        "https://",
    ] {
        assert!(!html.contains(banned), "the page contains {banned:?}");
    }
    assert!(html.starts_with("<!doctype html>"));
    assert!(html.contains("<style>"));
    assert!(html.contains("prefers-color-scheme: dark"));
}
