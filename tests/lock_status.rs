//! CLI tests for `lock --status`, and for a write that finds a changed file or a linked worktree.

mod common;
#[path = "support/lock_lease.rs"]
mod lock_lease_support;

use std::path::Path;
#[cfg(feature = "test-hooks")]
use std::time::Duration;
use tempfile::TempDir;

#[cfg(feature = "test-hooks")]
use common::read_text;
use common::{git, parse_json, setup_proj, stderr_text, stdout_text};
use lock_lease_support::LEASE_BODY;

#[test]
fn status_works_before_any_state_exists_without_creating_dot_todo() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _todo_file) = setup_proj(&tmp, LEASE_BODY);

    let out = common::run_todo(&home, &work, &["--json", "status"], &[]).unwrap();
    assert!(out.status.success());
    let parsed: serde_json::Value = parse_json(&out.stdout);
    assert_eq!(parsed["schema"], "todo.status.v1");
    assert_eq!(parsed["ok"], true);
    assert_eq!(parsed["data"]["write_lock"]["held"], false);
    assert!(parsed["data"]["lease"].is_null());
    assert!(!work.join(".todo").exists());

    let text_out = common::run_todo(&home, &work, &["status"], &[]).unwrap();
    assert!(text_out.status.success());
    let stdout = stdout_text(&text_out);
    assert!(stdout.contains("Write lock: free"));
    assert!(stdout.contains("Lease: none"));
}

#[cfg(feature = "test-hooks")]
#[test]
fn status_shows_active_write_lock_holder_without_waiting() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _todo_file) = setup_proj(&tmp, LEASE_BODY);
    let ready = tmp.path().join("status.ready");
    let ready_str = ready.to_string_lossy().into_owned();

    let mut holder = common::spawn_todo(
        &home,
        &work,
        &[
            "__test-append",
            "--agent",
            "lock-owner",
            "--text",
            "x",
            "--hold-ms",
            "20000",
            "--ready-file",
            &ready_str,
        ],
        &[],
    )
    .unwrap();
    let holder_pid = holder.id();

    common::wait_for_file(&ready, Duration::from_secs(5)).unwrap();

    // A status that waited for the write lock would wait the whole lock timeout, here 10 s (the
    // holder keeps the lock for 20 s). Status takes well under a second when it does not wait, so
    // the timeout is a bound that does not depend on how fast the machine is.
    let lock_wait = Duration::from_secs(10);
    let lock_wait_ms = lock_wait.as_millis().to_string();
    let start = std::time::Instant::now();
    let status_out = common::run_todo(
        &home,
        &work,
        &["--json", "status"],
        &[("TODO_TEST_LOCK_WAIT_MS", lock_wait_ms.as_str())],
    )
    .unwrap();
    let elapsed = start.elapsed();

    assert!(status_out.status.success());
    assert!(
        elapsed < lock_wait,
        "status took {elapsed:?}, so it waited for the write lock"
    );
    let parsed: serde_json::Value = parse_json(&status_out.stdout);
    assert_eq!(parsed["data"]["write_lock"]["held"], true);
    assert_eq!(
        parsed["data"]["write_lock"]["holder"]["agent"],
        "lock-owner"
    );
    assert_eq!(parsed["data"]["write_lock"]["holder"]["pid"], holder_pid);

    holder.kill().unwrap();
    let _ = holder.wait();
}

#[cfg(feature = "test-hooks")]
#[test]
fn cli_changed_during_write_exits_3_and_leaves_no_tmp() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(&tmp, LEASE_BODY);
    let ready = tmp.path().join("before-rename.ready");
    let ready_str = ready.to_string_lossy().into_owned();

    let writer = common::spawn_todo(
        &home,
        &work,
        &[
            "--json",
            "__test-append",
            "--agent",
            "writer-1",
            "--text",
            "our-line",
        ],
        &[
            ("TODO_TEST_BEFORE_RENAME_READY_FILE", &ready_str),
            ("TODO_TEST_BEFORE_RENAME_HOLD_MS", "400"),
        ],
    )
    .unwrap();

    common::wait_for_file(&ready, Duration::from_secs(5)).unwrap();

    // Modify TODO.md externally right before rename.
    let external = "<!-- TEST FIXTURE: invented data, not a real task list -->\n# External\n";
    std::fs::write(&todo_file, external).unwrap();

    let output = writer.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(3));
    let parsed: serde_json::Value = parse_json(&output.stdout);
    assert_eq!(parsed["error"]["code"], "CHANGED_DURING_WRITE");
    assert_eq!(read_text(&todo_file), external);

    let tmp_count = std::fs::read_dir(&work)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .count();
    assert_eq!(tmp_count, 0);
}

#[test]
fn linked_worktree_status_works_with_git_removed_from_path() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    std::fs::create_dir_all(&home).unwrap();
    let main_repo = tmp.path().join("main-repo");
    let wt_dir = tmp.path().join("wt-no-git");
    std::fs::create_dir_all(&main_repo).unwrap();

    git(&main_repo, &["init"]);
    let main_todo = main_repo.join("TODO.md");
    std::fs::write(
        &main_todo,
        "<!-- TEST FIXTURE: invented data, not a real task list -->\n# Main\n",
    )
    .unwrap();
    git(&main_repo, &["add", "."]);
    git(&main_repo, &["commit", "-m", "init"]);
    git(
        &main_repo,
        &["worktree", "add", "-b", "wt", wt_dir.to_str().unwrap()],
    );

    // Run `todo status --json` with PATH cleared so git cannot be found.
    let out = common::run_todo(&home, &wt_dir, &["--json", "status"], &[("PATH", "")]).unwrap();
    assert!(
        out.status.success(),
        "status failed without git on PATH: {}",
        stderr_text(&out)
    );
    let parsed: serde_json::Value = parse_json(&out.stdout);
    let reported = Path::new(parsed["data"]["file"].as_str().unwrap());
    assert_eq!(
        std::fs::canonicalize(reported).unwrap(),
        std::fs::canonicalize(&main_todo).unwrap()
    );
}
