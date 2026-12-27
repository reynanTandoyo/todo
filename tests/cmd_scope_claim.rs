//! CLI tests for `claim` and `show --json` with the `files` field: a claim is refused while another
//! agent holds the files (R-SCOPE-1, R-CLAIM-2, TEST-5).

// The helpers panic when a command or a file is wrong, which is how a test fails, as in the other
// test files (AGENTS.md "Test rules").
#![allow(clippy::expect_used, clippy::panic, clippy::unwrap_used)]

mod common;
#[path = "support/scope.rs"]
mod scope_support;

use common::{parse_json, setup_proj, stderr_text, stdout_text};
use scope_support::{block, body, fresh_claim, run};
use std::fs;
use tempfile::TempDir;
use todo::doc::{Document, Status};

#[test]
fn claim_is_refused_with_files_busy_naming_the_task_in_the_way() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(
        &tmp,
        &body(&[
            block(1, "Shader", "open", "—", "P1", None, Some("src/a.c")),
            block(
                2,
                "Shader part two",
                "open",
                "—",
                "P1",
                None,
                Some("src/a.c"),
            ),
        ]),
    );
    let first = run(&home, &work, &["--agent", "alice", "claim", "T-001"]);
    assert!(first.status.success(), "stderr: {}", stderr_text(&first));
    let before = fs::read(&todo_file).unwrap();

    let out = run(
        &home,
        &work,
        &["--json", "--agent", "bob", "claim", "T-002"],
    );
    assert_eq!(out.status.code(), Some(1), "stdout: {}", stdout_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "FILES_BUSY", "{json}");
    assert_eq!(json["error"]["task"], "T-002");
    assert_eq!(json["error"]["files_busy"][0], "T-001");
    let message = json["error"]["message"].as_str().unwrap();
    assert!(message.contains("T-001"), "{message}");
    assert!(message.contains("--force"), "{message}");
    // A refusal writes nothing.
    assert_eq!(fs::read(&todo_file).unwrap(), before);
}

#[test]
fn claim_with_force_takes_the_files_and_records_the_override() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(
        &tmp,
        &body(&[
            block(1, "Shader", "open", "—", "P1", None, Some("src/a.c")),
            block(
                2,
                "Shader part two",
                "open",
                "—",
                "P1",
                None,
                Some("src/a.c"),
            ),
        ]),
    );
    let first = run(&home, &work, &["--agent", "alice", "claim", "T-001"]);
    assert!(first.status.success(), "stderr: {}", stderr_text(&first));

    let out = run(
        &home,
        &work,
        &["claim", "T-002", "--agent", "bob", "--force"],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let text = fs::read_to_string(&todo_file).unwrap();
    assert!(
        text.contains("forced claim (files held by T-001)"),
        "the override note is missing:\n{text}"
    );
    let doc = Document::parse_bytes(text.as_bytes()).unwrap();
    let t2 = doc
        .tasks
        .iter()
        .find(|t| t.title == "Shader part two")
        .unwrap();
    assert_eq!(t2.status, Status::Claimed);
    assert_eq!(t2.owner.as_deref(), Some("bob"));
}

#[test]
fn forced_takeover_of_a_live_claim_still_notes_the_files_others_hold() {
    let tmp = TempDir::new().unwrap();
    let claimed = fresh_claim();
    let (home, work, todo_file) = setup_proj(
        &tmp,
        &body(&[
            block(
                1,
                "Shader",
                "claimed",
                "alice",
                "P1",
                Some(&claimed),
                Some("src/a.rs"),
            ),
            block(
                2,
                "Shader part two",
                "claimed",
                "bob",
                "P1",
                Some(&claimed),
                Some("src/a.rs"),
            ),
        ]),
    );

    // alice's claim of T-001 is fresh, so carol may take it only with --force. The files are held
    // by bob's T-002, so the takeover still records that override in T-001.
    let out = run(
        &home,
        &work,
        &["claim", "T-001", "--agent", "carol", "--force"],
    );
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
    let text = fs::read_to_string(&todo_file).unwrap();
    assert!(
        text.contains("forced claim (files held by T-002)"),
        "the override note is missing:\n{text}"
    );
    let doc = Document::parse_bytes(text.as_bytes()).unwrap();
    let t1 = doc.tasks.iter().find(|t| t.title == "Shader").unwrap();
    assert_eq!(t1.status, Status::Claimed);
    assert_eq!(t1.owner.as_deref(), Some("carol"));
}

#[test]
fn a_task_without_files_is_claimed_while_others_hold_files() {
    let tmp = TempDir::new().unwrap();
    let (home, work, _todo) = setup_proj(
        &tmp,
        &body(&[
            block(1, "Shader", "open", "—", "P1", None, Some("src/a.c")),
            block(2, "Notes", "open", "—", "P1", None, None),
        ]),
    );
    let first = run(&home, &work, &["--agent", "alice", "claim", "T-001"]);
    assert!(first.status.success(), "stderr: {}", stderr_text(&first));

    let out = run(&home, &work, &["--agent", "bob", "claim", "T-002"]);
    assert!(out.status.success(), "stderr: {}", stderr_text(&out));
}

#[test]
fn files_busy_names_a_blocked_holder_with_its_owner() {
    let tmp = TempDir::new().unwrap();
    let claimed = fresh_claim();
    let (home, work, todo_file) = setup_proj(
        &tmp,
        &body(&[
            block(
                1,
                "Blocked shader",
                "blocked",
                "alice",
                "P1",
                Some(&claimed),
                Some("src/a.rs"),
            ),
            block(2, "Shader", "open", "—", "P0", None, Some("src/a.rs")),
        ]),
    );
    let before = fs::read(&todo_file).unwrap();

    let out = run(
        &home,
        &work,
        &["--json", "--agent", "bob", "claim", "T-002"],
    );
    assert_eq!(out.status.code(), Some(1), "stdout: {}", stdout_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "FILES_BUSY", "{json}");
    assert_eq!(json["error"]["files_busy"][0], "T-001");
    let message = json["error"]["message"].as_str().unwrap();
    assert!(
        message.contains(
            "T-001 (blocked, owned by alice; if nobody works on it, todo release T-001 --force frees its files)"
        ),
        "{message}"
    );
    // A refusal writes nothing.
    assert_eq!(fs::read(&todo_file).unwrap(), before);
}

#[test]
fn releasing_a_blocked_holder_frees_its_files() {
    let tmp = TempDir::new().unwrap();
    let claimed = fresh_claim();
    let (home, work, todo_file) = setup_proj(
        &tmp,
        &body(&[
            block(
                1,
                "Blocked shader",
                "blocked",
                "alice",
                "P1",
                Some(&claimed),
                Some("src/a.rs"),
            ),
            block(2, "Shader", "open", "—", "P0", None, Some("src/a.rs")),
        ]),
    );
    // While alice's blocked T-001 holds src/a.rs, bob cannot claim T-002.
    let refused = run(&home, &work, &["--agent", "bob", "claim", "T-002"]);
    assert_eq!(
        refused.status.code(),
        Some(1),
        "stdout: {}",
        stdout_text(&refused)
    );

    // Releasing T-001 keeps it blocked, removes its owner and frees its files.
    let release = run(
        &home,
        &work,
        &["--agent", "bob", "release", "T-001", "--force"],
    );
    assert!(
        release.status.success(),
        "stderr: {}",
        stderr_text(&release)
    );
    let doc = Document::parse_bytes(&fs::read(&todo_file).unwrap()).unwrap();
    let t1 = doc
        .tasks
        .iter()
        .find(|t| t.title == "Blocked shader")
        .unwrap();
    assert_eq!(t1.status, Status::Blocked);
    assert_eq!(t1.owner, None);

    let claim = run(
        &home,
        &work,
        &["--json", "--agent", "bob", "claim", "T-002"],
    );
    assert!(claim.status.success(), "stderr: {}", stderr_text(&claim));
    let doc = Document::parse_bytes(&fs::read(&todo_file).unwrap()).unwrap();
    let t2 = doc.tasks.iter().find(|t| t.title == "Shader").unwrap();
    assert_eq!(t2.status, Status::Claimed);
    assert_eq!(t2.owner.as_deref(), Some("bob"));
}

#[test]
fn files_busy_names_a_claimed_holder_with_its_owner() {
    let tmp = TempDir::new().unwrap();
    let claimed = fresh_claim();
    let (home, work, todo_file) = setup_proj(
        &tmp,
        &body(&[
            block(
                1,
                "Shader",
                "claimed",
                "alice",
                "P1",
                Some(&claimed),
                Some("src/a.rs"),
            ),
            block(
                2,
                "Shader part two",
                "open",
                "—",
                "P0",
                None,
                Some("src/a.rs"),
            ),
        ]),
    );
    let before = fs::read(&todo_file).unwrap();

    let out = run(
        &home,
        &work,
        &["--json", "--agent", "bob", "claim", "T-002"],
    );
    assert_eq!(out.status.code(), Some(1), "stdout: {}", stdout_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["error"]["code"], "FILES_BUSY", "{json}");
    assert_eq!(json["error"]["files_busy"][0], "T-001");
    let message = json["error"]["message"].as_str().unwrap();
    assert!(message.contains("T-001 (claimed by alice)"), "{message}");
    assert_eq!(fs::read(&todo_file).unwrap(), before);
}

#[test]
fn refreshing_an_own_live_claim_takes_no_new_files_after_another_forced_them() {
    let tmp = TempDir::new().unwrap();
    let (home, work, todo_file) = setup_proj(
        &tmp,
        &body(&[
            block(1, "Shader", "open", "—", "P1", None, Some("src/a.rs")),
            block(
                2,
                "Shader part two",
                "open",
                "—",
                "P1",
                None,
                Some("src/a.rs"),
            ),
        ]),
    );
    let first = run(&home, &work, &["--agent", "alice", "claim", "T-001"]);
    assert!(first.status.success(), "stderr: {}", stderr_text(&first));
    let forced = run(
        &home,
        &work,
        &["claim", "T-002", "--agent", "bob", "--force"],
    );
    assert!(forced.status.success(), "stderr: {}", stderr_text(&forced));
    let before = fs::read_to_string(&todo_file).unwrap();
    assert_eq!(before.matches("forced claim").count(), 1, "{before}");

    // bob's forced claim of T-002 now holds src/a.rs as well. alice refreshes her own live claim on
    // T-001, which takes no new files, so it is not refused and adds no note.
    let refresh = run(&home, &work, &["--agent", "alice", "claim", "T-001"]);
    assert!(
        refresh.status.success(),
        "stderr: {}",
        stderr_text(&refresh)
    );
    let after = fs::read_to_string(&todo_file).unwrap();
    assert_eq!(after.matches("forced claim").count(), 1, "{after}");
    let doc = Document::parse_bytes(after.as_bytes()).unwrap();
    let t1 = doc.tasks.iter().find(|t| t.title == "Shader").unwrap();
    assert_eq!(t1.status, Status::Claimed);
    assert_eq!(t1.owner.as_deref(), Some("alice"));
}

#[test]
fn show_json_lists_the_other_claims_that_hold_the_files() {
    let tmp = TempDir::new().unwrap();
    let claimed = fresh_claim();
    let (home, work, _todo) = setup_proj(
        &tmp,
        &body(&[
            block(
                1,
                "Alice shader",
                "claimed",
                "alice",
                "P1",
                Some(&claimed),
                Some("src/a.c"),
            ),
            block(2, "Open shader", "open", "—", "P1", None, Some("src/a.c")),
            block(
                3,
                "Carol shader",
                "claimed",
                "carol",
                "P1",
                Some(&claimed),
                Some("src/a.c"),
            ),
        ]),
    );

    let open = run(&home, &work, &["--json", "show", "T-002"]);
    assert!(open.status.success(), "stderr: {}", stderr_text(&open));
    let json = parse_json(&open.stdout);
    assert_eq!(json["data"]["ready"], false, "{json}");
    let busy = json["data"]["files_busy"].as_array().unwrap();
    let ids: Vec<&str> = busy.iter().map(|b| b["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["T-001", "T-003"]);
    assert_eq!(busy[1]["owner"], "carol");
    assert_eq!(busy[1]["status"], "claimed");

    // For alice's own T-001, only carol's claim is in the way: her own claim is not listed.
    let own = run(&home, &work, &["--json", "show", "T-001"]);
    let json = parse_json(&own.stdout);
    let ids: Vec<&str> = json["data"]["files_busy"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["T-003"]);
}
