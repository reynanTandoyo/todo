//! CLI tests for how a check is started and stopped: its environment, its output, its folder, and the
//! processes it leaves (T-158, T-172; R-VERIFY-1).

mod common;
#[path = "support/verify.rs"]
mod verify_support;

use common::{git, parse_json, read_text, run_todo, setup_proj, stderr_text, write_toml};
use std::fs;
use std::path::Path;
use tempfile::TempDir;
use verify_support::{NOW, assert_json_error, claimed_with_verify, marker_check, todo};

/// A check that prints a line and passes.
fn chatty_check() -> String {
    if cfg!(windows) {
        "Write-Output \"chatter\"; exit 0".to_string()
    } else {
        "echo chatter; exit 0".to_string()
    }
}

#[test]
fn a_check_starts_with_the_environment_todo_was_started_with() {
    let tmp = TempDir::new().unwrap();
    let line = if cfg!(windows) {
        "Set-Content -Path env.txt -Value \"$env:VIRTUAL_ENV|$env:UV_PROJECT_ENVIRONMENT\""
    } else {
        "echo \"$VIRTUAL_ENV|$UV_PROJECT_ENVIRONMENT\" > env.txt"
    };
    let body = claimed_with_verify(line);
    let (home, work, _todo_file) = setup_proj(&tmp, &body);

    let out = run_todo(
        &home,
        &work,
        &["verify", "T-001", "--agent", "alice"],
        &[
            ("TODO_TEST_NOW", NOW),
            ("VIRTUAL_ENV", "venv-of-the-caller"),
            ("UV_PROJECT_ENVIRONMENT", "uv-env-of-the-caller"),
        ],
    )
    .unwrap();
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let seen = read_text(&work.join("env.txt"));
    assert_eq!(
        seen.trim(),
        "venv-of-the-caller|uv-env-of-the-caller",
        "the check must see todo's own environment, unchanged"
    );
}

#[test]
fn the_output_of_a_passing_check_never_breaks_json() {
    let tmp = TempDir::new().unwrap();
    let body = claimed_with_verify(&chatty_check());
    let (home, work, _todo_file) = setup_proj(&tmp, &body);

    let out = todo(
        &home,
        &work,
        &["--json", "done", "T-001", "--agent", "alice"],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["schema"], "todo.done.v1");
    assert_eq!(json["ok"], true);
}

#[test]
fn a_check_runs_in_the_folder_of_todo_md() {
    let tmp = TempDir::new().unwrap();
    let body = claimed_with_verify(&marker_check("ran.txt"));
    let (home, work, _todo_file) = setup_proj(&tmp, &body);

    let out = todo(&home, &work, &["done", "T-001", "--agent", "alice"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    assert!(
        work.join("ran.txt").exists(),
        "the check ran in the folder of TODO.md"
    );
}

#[test]
fn a_check_in_a_linked_worktree_runs_in_the_matching_folder_of_that_worktree() {
    let tmp = TempDir::new().unwrap();
    let main_repo = tmp.path().join("main-repo");
    let wt = tmp.path().join("wt-feature");
    let home = tmp.path().join("home");
    fs::create_dir_all(&main_repo).unwrap();
    fs::create_dir_all(&home).unwrap();

    git(&main_repo, &["init"]);
    let verify = format!("verify: {}", marker_check("ran.txt"));
    fs::write(
        main_repo.join("TODO.md"),
        claimed_with_verify(&marker_check("ran.txt")),
    )
    .unwrap();
    git(&main_repo, &["add", "."]);
    git(&main_repo, &["commit", "-m", "initial"]);
    git(
        &main_repo,
        &["worktree", "add", "-b", "feature", wt.to_str().unwrap()],
    );
    assert!(read_text(&main_repo.join("TODO.md")).contains(&verify));

    // Run from the worktree: the file is the main checkout's, the check runs in the worktree.
    let out = todo(&home, &wt, &["done", "T-001", "--agent", "alice"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    assert!(
        wt.join("ran.txt").exists(),
        "the check runs in the worktree"
    );
    assert!(
        !main_repo.join("ran.txt").exists(),
        "not in the main checkout"
    );
    assert!(read_text(&main_repo.join("TODO.md")).contains("- status: done\n"));
}

// ---------------------------------------------------------------------------------------------
// The processes a check starts are stopped with it (T-172)
// ---------------------------------------------------------------------------------------------

/// A check that starts a child process, which writes a line to `hb.txt` about every second (Windows)
/// or tenth of a second (elsewhere), waits until the child has written (at most 60 seconds), and
/// then waits `wait_seconds` in the shell itself. The child is a process of the check, not of the
/// shell.
///
/// On Windows the child is `cmd.exe`, which starts in milliseconds, where a new PowerShell can take
/// over ten seconds on a busy PC. The shell waits for the first line, so the check never ends
/// before its child has written anything (T-219).
fn heartbeat_check(wait_seconds: u32) -> String {
    if cfg!(windows) {
        format!(
            r#"Start-Process -NoNewWindow -FilePath cmd.exe -ArgumentList '/d /c "for /l %i in (0,0,1) do (echo beat>>hb.txt & ping -n 2 127.0.0.1 >nul)"'; $n = 0; while (-not (Test-Path hb.txt) -and $n -lt 600) {{ Start-Sleep -Milliseconds 100; $n++ }}; Start-Sleep -Seconds {wait_seconds}"#
        )
    } else {
        format!(
            "(while true; do echo beat >> hb.txt; sleep 0.1; done) & n=0; while [ ! -s hb.txt ] && [ $n -lt 600 ]; do sleep 0.1; n=$((n+1)); done; sleep {wait_seconds}"
        )
    }
}

/// The size of `hb.txt` in the folder, or 0 while it does not exist.
fn heartbeat_len(work: &Path) -> u64 {
    fs::metadata(work.join("hb.txt"))
        .map(|m| m.len())
        .unwrap_or(0)
}

#[test]
fn a_timeout_stops_the_child_processes_of_the_check_and_not_only_the_shell() {
    let tmp = TempDir::new().unwrap();
    let body = claimed_with_verify(&heartbeat_check(30));
    let (home, work, _todo_file) = setup_proj(&tmp, &body);
    // The timeout leaves the child time to start on a busy PC; the check itself waits 30 seconds
    // after the child's first line, so it still ends by the timeout.
    write_toml(&work, "verify_timeout_seconds = 10\n");

    let out = todo(
        &home,
        &work,
        &["--json", "verify", "T-001", "--agent", "planner"],
    );
    let json = assert_json_error(&out, "VERIFY_FAILED", 1);
    assert_eq!(json["error"]["timed_out"], true, "{json}");

    // The child wrote before the timeout; after the stop it must write no more.
    std::thread::sleep(std::time::Duration::from_millis(500));
    let before = heartbeat_len(&work);
    assert!(
        before > 0,
        "the child process wrote nothing before the timeout"
    );
    std::thread::sleep(std::time::Duration::from_secs(2));
    assert_eq!(
        heartbeat_len(&work),
        before,
        "the child process kept running after the timeout"
    );
}

#[test]
fn a_check_that_ends_normally_leaves_no_child_process_running() {
    let tmp = TempDir::new().unwrap();
    let body = claimed_with_verify(&heartbeat_check(1));
    let (home, work, _todo_file) = setup_proj(&tmp, &body);

    let out = todo(&home, &work, &["verify", "T-001", "--agent", "planner"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));

    std::thread::sleep(std::time::Duration::from_millis(500));
    let before = heartbeat_len(&work);
    assert!(
        before > 0,
        "the child process wrote nothing during the check"
    );
    std::thread::sleep(std::time::Duration::from_secs(2));
    assert_eq!(
        heartbeat_len(&work),
        before,
        "the child process outlived the check"
    );
}
