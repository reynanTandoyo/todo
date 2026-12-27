//! Performance tests on a generated 5,000-entry `TODO.md` (T-065, T-105, T-106, T-165; NFR-3, TEST-9).
//!
//! Two files are generated: the flat 5,000-task file (T-065) and a variant of it whose entries
//! form a milestone tree four levels deep (T-105). The HTML report is timed on the milestone tree
//! (T-106): one page, and the page for every project of a register that holds ten such projects.
//! The one page is timed again on the same tree with a summary on every task and a done note on
//! every done task, so the page carries the text a reader sees (T-204).
//! All of them run in CI, and not in a normal local `cargo test`. Run them in release mode with:
//! `cargo test --release --test perf -- --ignored`

mod common;
#[path = "support/perf_lists.rs"]
mod perf_lists_support;

use common::{stderr_text, stdout_text};
use perf_lists_support::{
    LOWER_PER_MIDDLE, MIDDLE_PER_TOP, TOP_MILESTONES, TOTAL_ENTRIES, generate_5000_task_file,
    generate_described_milestone_tree_file, generate_milestone_tree_file,
    generate_planned_milestone_tree_file, project_with,
};
use std::fs;
use std::path::Path;
use std::process::Output;
use std::time::{Duration, Instant};
use tempfile::TempDir;

/// A depth-1 milestone with the most entries below it: `list --milestone` lists the whole branch.
const TOP_MILESTONE: &str = "T-0001";

/// A depth-3 milestone, the parent of the written task and of the timed `add`.
const DEEP_MILESTONE: &str = "T-0101";

/// An open task at depth 4 (its chain is T-0002, T-0017, T-0101), used by `show` and `note`.
const DEEP_TASK: &str = "T-2501";

/// Runs `todo` with `args` in `work`, with `HOME` and `APPDATA` in `home` (TEST-8), and returns
/// its output and how long it took. The command must succeed.
fn run_todo(home: &Path, work: &Path, args: &[&str]) -> (Output, Duration) {
    run_todo_env(home, work, args, &[])
}

/// [`run_todo`] with more environment variables, such as `TODO_REGISTER` for the project register.
fn run_todo_env(
    home: &Path,
    work: &Path,
    args: &[&str],
    env: &[(&str, &Path)],
) -> (Output, Duration) {
    let start = Instant::now();
    let mut command = common::todo_bin();
    command
        .args(args)
        .current_dir(work)
        .env("HOME", home)
        .env("USERPROFILE", home)
        .env("APPDATA", home);
    for (key, value) in env {
        command.env(key, value);
    }
    let output = command.output().unwrap();
    let elapsed = start.elapsed();
    assert!(
        output.status.success(),
        "command {:?} failed: {}",
        args,
        stderr_text(&output)
    );
    (output, elapsed)
}

/// Median of five runs per command, so one slow outlier on a busy CI runner doesn't decide.
fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

#[test]
#[ignore = "Performance benchmark (NFR-3, TEST-9); run with: cargo test --release --test perf -- --ignored"]
fn perf_5000_tasks_list_show_and_write_meet_nfr3_budgets() {
    let body = generate_5000_task_file();
    assert!(
        body.len() >= 500_000,
        "expected ~600 KB file, got {} bytes",
        body.len()
    );
    let (_tmp, home, work) = project_with(&body);

    let run = |args: &[&str]| run_todo(&home, &work, args).1;

    // Warm up the file-system cache, plus one untimed write so no measured write pays the
    // one-off costs (creating the state folder, the first snapshot, antivirus scanning of new
    // files on CI runners). NFR-3 is about steady-state speed.
    let _ = run(&["show", "T-0001"]);
    let _ = run(&["note", "T-0001", "warm-up", "--agent", "perf-bot"]);

    let list_time = median((0..5).map(|_| run(&["list"])).collect());
    let show_time = median((0..5).map(|_| run(&["show", "T-2500"])).collect());
    let note_time = median(
        (0..5)
            .map(|_| {
                run(&[
                    "note",
                    "T-2500",
                    "perf benchmark note",
                    "--agent",
                    "perf-bot",
                ])
            })
            .collect(),
    );
    let write_time = median(
        (0..5)
            .map(|i| {
                let title = format!("Perf benchmark added task {i}");
                run(&[
                    "add",
                    "--title",
                    &title,
                    "--priority",
                    "P1",
                    "--difficulty",
                    "3",
                    "--agent",
                    "perf-bot",
                ])
            })
            .collect(),
    );

    eprintln!(
        "NFR-3 timings (5,000 tasks, {} bytes): list={:?}, show={:?}, note={:?}, add={:?}",
        body.len(),
        list_time,
        show_time,
        note_time,
        write_time
    );

    assert!(
        list_time < Duration::from_millis(100),
        "list took {:?} (budget < 100 ms)",
        list_time
    );
    assert!(
        show_time < Duration::from_millis(100),
        "show took {:?} (budget < 100 ms)",
        show_time
    );
    assert!(
        note_time < Duration::from_millis(200),
        "write (note) took {:?} (budget < 200 ms)",
        note_time
    );
    assert!(
        write_time < Duration::from_millis(200),
        "write (add) took {:?} (budget < 200 ms)",
        write_time
    );
}

#[test]
#[ignore = "Performance benchmark (NFR-3, TEST-9, T-105); run with: cargo test --release --test perf -- --ignored"]
fn perf_5000_entry_milestone_tree_meets_nfr3_budgets() {
    let body = generate_milestone_tree_file();
    assert!(
        body.len() >= 500_000,
        "expected ~600 KB file, got {} bytes",
        body.len()
    );
    assert_eq!(
        body.matches("\n### T-").count(),
        TOTAL_ENTRIES,
        "the variant must hold {TOTAL_ENTRIES} entries"
    );
    let (_tmp, home, work) = project_with(&body);

    // Untimed sanity check that the file really is four levels deep: `show` of a depth-4 task
    // prints three milestones above it, from the top down.
    let (shown, _) = run_todo(&home, &work, &["show", DEEP_TASK]);
    let chain = stdout_text(&shown)
        .lines()
        .skip_while(|line| !line.starts_with("Milestones above"))
        .skip(1)
        .take_while(|line| line.starts_with("- ") || line.starts_with("  goal:"))
        .filter(|line| line.starts_with("- "))
        .count();
    assert_eq!(
        chain, 3,
        "{DEEP_TASK} should have three milestones above it"
    );

    let run = |args: &[&str]| run_todo(&home, &work, args).1;

    // Warm-up as in the flat test. The first write also adds the tool stamp to the file.
    let _ = run(&["tree"]);
    let _ = run(&["note", DEEP_TASK, "warm-up", "--agent", "perf-bot"]);

    let tree_time = median((0..5).map(|_| run(&["tree"])).collect());
    let next_time = median((0..5).map(|_| run(&["next"])).collect());
    let list_time = median(
        (0..5)
            .map(|_| run(&["list", "--milestone", TOP_MILESTONE]))
            .collect(),
    );
    let show_time = median((0..5).map(|_| run(&["show", DEEP_TASK])).collect());
    let note_time = median(
        (0..5)
            .map(|_| {
                run(&[
                    "note",
                    DEEP_TASK,
                    "perf benchmark note",
                    "--agent",
                    "perf-bot",
                ])
            })
            .collect(),
    );
    let write_time = median(
        (0..5)
            .map(|i| {
                let title = format!("Perf benchmark added task under a milestone {i}");
                run(&[
                    "add",
                    "--title",
                    &title,
                    "--priority",
                    "P1",
                    "--difficulty",
                    "3",
                    "--milestone",
                    DEEP_MILESTONE,
                    "--agent",
                    "perf-bot",
                ])
            })
            .collect(),
    );

    eprintln!(
        "NFR-3 milestone-tree timings (5,000 entries, four levels, {} bytes): tree={:?}, next={:?}, \
         list --milestone={:?}, show={:?}, note={:?}, add --milestone={:?}",
        body.len(),
        tree_time,
        next_time,
        list_time,
        show_time,
        note_time,
        write_time
    );

    assert!(
        tree_time < Duration::from_millis(100),
        "tree took {:?} (budget < 100 ms)",
        tree_time
    );
    assert!(
        next_time < Duration::from_millis(100),
        "next took {:?} (budget < 100 ms)",
        next_time
    );
    assert!(
        list_time < Duration::from_millis(100),
        "list --milestone took {:?} (budget < 100 ms)",
        list_time
    );
    assert!(
        show_time < Duration::from_millis(100),
        "show took {:?} (budget < 100 ms)",
        show_time
    );
    assert!(
        note_time < Duration::from_millis(200),
        "write (note) took {:?} (budget < 200 ms)",
        note_time
    );
    assert!(
        write_time < Duration::from_millis(200),
        "write (add --milestone) took {:?} (budget < 200 ms)",
        write_time
    );
}

/// The HTML report budgets (T-106, T-204; NFR-3): one page of the milestone-tree file, with a
/// summary on every task and a done note on every done task, in under 500 ms and under 5 MB.
const REPORT_BUDGET: Duration = Duration::from_millis(500);

/// The all-projects page of [`REPORT_ALL_PROJECTS`] such projects, in under 5 s.
const REPORT_ALL_BUDGET: Duration = Duration::from_secs(5);

const PAGE_LIMIT_BYTES: u64 = 5 * 1024 * 1024;

/// Projects in the register of the all-projects test: "ten such projects" in NFR-3.
const REPORT_ALL_PROJECTS: usize = 10;

#[test]
#[ignore = "Performance benchmark (NFR-3, TEST-9, T-106); run with: cargo test --release --test perf -- --ignored"]
fn perf_5000_entry_milestone_tree_report_html_meets_nfr3_budget() {
    let body = generate_described_milestone_tree_file();
    let (_tmp, home, work) = project_with(&body);

    // Untimed warm-up: the first report also creates the state folder and the first history snapshot.
    let _ = run_todo(&home, &work, &["report", "--html"]);
    let report_time = median(
        (0..5)
            .map(|_| run_todo(&home, &work, &["report", "--html"]).1)
            .collect(),
    );
    let page_bytes = fs::metadata(work.join(".todo").join("report.html"))
        .unwrap()
        .len();

    eprintln!(
        "NFR-3 report timing (5,000 entries, four levels, summaries and done notes, {} bytes of TODO.md): report --html={:?}, page={} bytes",
        body.len(),
        report_time,
        page_bytes
    );
    assert!(
        report_time < REPORT_BUDGET,
        "report --html took {report_time:?} (budget < 500 ms)"
    );
    assert!(
        page_bytes < PAGE_LIMIT_BYTES,
        "the page is {page_bytes} bytes (budget < 5 MB)"
    );
}

#[test]
#[ignore = "Performance benchmark (NFR-3, TEST-9, T-106); run with: cargo test --release --test perf -- --ignored"]
fn perf_ten_milestone_tree_projects_report_html_all_meets_nfr3_budget() {
    let body = generate_milestone_tree_file();
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let register = tmp.path().join("per user").join("projects.json");
    fs::create_dir_all(&home).unwrap();

    // Ten projects, each a copy of the milestone-tree file, registered in a temporary register.
    for i in 1..=REPORT_ALL_PROJECTS {
        let name = format!("project {i:02}");
        let work = tmp.path().join(&name);
        fs::create_dir_all(&work).unwrap();
        fs::write(work.join("TODO.md"), body.as_bytes()).unwrap();
        let (added, _) = run_todo_env(
            &home,
            &work,
            &["project", "add", "--name", &name],
            &[("TODO_REGISTER", register.as_path())],
        );
        assert!(added.status.success(), "{}", stderr_text(&added));
    }

    let run_all = || {
        run_todo_env(
            &home,
            tmp.path(),
            &["report", "--html", "--all"],
            &[("TODO_REGISTER", register.as_path())],
        )
        .1
    };
    // Untimed warm-up, as for the single page.
    let _ = run_all();
    let all_time = median((0..5).map(|_| run_all()).collect());

    let page = register.with_file_name("report-all.html");
    let page_bytes = fs::metadata(&page).unwrap().len();
    let html = fs::read_to_string(&page).unwrap();
    assert_eq!(
        html.matches("<li class=\"project\">").count(),
        REPORT_ALL_PROJECTS,
        "every project must have its box on the page"
    );
    assert!(
        register
            .with_file_name("report-all-pages")
            .join("project-10.html")
            .is_file(),
        "the page of the last project is written next to the page"
    );

    eprintln!(
        "NFR-3 all-projects report timing ({REPORT_ALL_PROJECTS} projects of 5,000 entries, four levels): \
         report --html --all={:?}, page={} bytes",
        all_time, page_bytes
    );
    assert!(
        all_time < REPORT_ALL_BUDGET,
        "report --html --all took {all_time:?} (budget < 5 s)"
    );
}

/// The planning budgets of T-165 (NFR-3): `next`, `plan`, `waves` and `brief` each under 100 ms,
/// and `next --claim` under 200 ms, on the milestone-tree file. Every task is a level-1 task with
/// its files and detail, and a third of them share one file, so `waves` has to find the lanes of
/// a large wave.
#[test]
#[ignore = "Performance benchmark (NFR-3, TEST-9, T-165); run with: cargo test --release --test perf -- --ignored"]
fn perf_5000_entry_milestone_tree_next_plan_waves_brief_meet_budgets() {
    let body = generate_planned_milestone_tree_file();
    let milestone_count = TOP_MILESTONES + TOP_MILESTONES * MIDDLE_PER_TOP * (1 + LOWER_PER_MIDDLE);
    let task_count = TOTAL_ENTRIES - milestone_count;
    assert_eq!(
        body.matches("- difficulty: 1\n").count(),
        task_count,
        "every task must have a level"
    );
    assert_eq!(
        body.matches("- files: ").count(),
        task_count,
        "every task must have files"
    );
    assert_eq!(
        body.matches("- files: src/shared/common.rs\n").count(),
        task_count.div_ceil(3),
        "a third of the tasks must share one file"
    );
    let (_tmp, home, work) = project_with(&body);

    // Untimed warm-up of every command, so the first run does not pay the file-system cache.
    for args in [
        &["next"][..],
        &["plan"],
        &["waves"],
        &["brief", DEEP_TASK],
        &["next", "--claim", "--new", "--agent", "perf-bot"],
    ] {
        let _ = run_todo(&home, &work, args);
    }

    let next_time = median(
        (0..5)
            .map(|_| run_todo(&home, &work, &["next"]).1)
            .collect(),
    );
    let plan_time = median(
        (0..5)
            .map(|_| run_todo(&home, &work, &["plan"]).1)
            .collect(),
    );
    let waves_time = median(
        (0..5)
            .map(|_| run_todo(&home, &work, &["waves"]).1)
            .collect(),
    );
    let brief_time = median(
        (0..5)
            .map(|_| run_todo(&home, &work, &["brief", DEEP_TASK]).1)
            .collect(),
    );
    let claim_time = median(
        (0..5)
            .map(|_| {
                run_todo(
                    &home,
                    &work,
                    &["next", "--claim", "--new", "--agent", "perf-bot"],
                )
                .1
            })
            .collect(),
    );

    eprintln!(
        "NFR-3 planning timings (5,000 entries, four levels, {} tasks at level 1, {} bytes): \
         next={:?}, plan={:?}, waves={:?}, brief={:?}, next --claim={:?}",
        task_count,
        body.len(),
        next_time,
        plan_time,
        waves_time,
        brief_time,
        claim_time
    );

    assert!(
        next_time < Duration::from_millis(100),
        "next took {next_time:?} (budget < 100 ms)"
    );
    assert!(
        plan_time < Duration::from_millis(100),
        "plan took {plan_time:?} (budget < 100 ms)"
    );
    assert!(
        waves_time < Duration::from_millis(100),
        "waves took {waves_time:?} (budget < 100 ms)"
    );
    assert!(
        brief_time < Duration::from_millis(100),
        "brief took {brief_time:?} (budget < 100 ms)"
    );
    assert!(
        claim_time < Duration::from_millis(200),
        "next --claim took {claim_time:?} (budget < 200 ms)"
    );
}
