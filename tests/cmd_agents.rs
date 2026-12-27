//! CLI tests for setting up a project: `init`, `agents install`, `skill install`, and the folder that
//! the agent commands write to (R-AGENT-3, R-AGENT-5).

mod common;

use common::{parse_json, read_text, read_todo, run_in, stderr_text, stdout_text};
use serde_json::Value;
use std::fs;
use tempfile::TempDir;

#[test]
fn agents_install_and_check_preserve_surrounding_bytes_and_report_missing_or_outdated() {
    let dir = TempDir::new().expect("tempdir");
    let agents_path = dir.path().join("AGENTS.md");

    // The agent files are in the folder of TODO.md, so there is a TODO.md (R-AGENT-3).
    let init = run_in(dir.path(), &["init"]);
    assert!(init.status.success(), "init failed: {}", stderr_text(&init));

    // 1. Missing file -> agents check exits 1.
    let missing_check = run_in(dir.path(), &["agents", "check"]);
    assert_eq!(missing_check.status.code(), Some(1));
    assert!(stdout_text(&missing_check).contains("missing"));

    // 2. Existing file with CRLF and no block -> agents check exits 1.
    let prefix = "# Repo Rules\r\n\r\nKeep this exact CRLF header.\r\n";
    fs::write(&agents_path, prefix).expect("write AGENTS.md");
    let no_block_check = run_in(dir.path(), &["agents", "check"]);
    assert_eq!(no_block_check.status.code(), Some(1));
    assert!(stdout_text(&no_block_check).contains("missing agent rules block"));

    // 3. Preview without --yes makes no changes.
    let preview = run_in(dir.path(), &["agents", "install"]);
    assert!(preview.status.success());
    assert!(stdout_text(&preview).contains("pass --yes"));
    assert_eq!(fs::read(&agents_path).expect("read"), prefix.as_bytes());

    // 4. Install --yes adds block while preserving prefix bytes.
    let install = run_in(dir.path(), &["agents", "install", "--yes"]);
    assert!(
        install.status.success(),
        "install failed: {}",
        stderr_text(&install)
    );
    let installed_bytes = fs::read(&agents_path).expect("read installed");
    assert!(
        installed_bytes.starts_with(prefix.as_bytes()),
        "prefix bytes were altered!"
    );

    // 5. Check now passes with exit 0.
    let ok_check = run_in(dir.path(), &["agents", "check", "--json"]);
    assert!(ok_check.status.success());
    let ok_json: Value = parse_json(&ok_check.stdout);
    assert_eq!(ok_json["data"]["status"], "current");

    // 6. Outdated block in CLAUDE.md with preserved prefix + suffix CRLF bytes.
    let claude_path = dir.path().join("CLAUDE.md");
    let claude_prefix = "# Claude Rules\r\n\r\n<!-- todo:begin -->\r\n";
    let claude_suffix = "<!-- todo:end -->\r\n\r\n## Footer\r\nUntouched CRLF footer.\r\n";
    let outdated = format!("{claude_prefix}Old rules.\r\n{claude_suffix}");
    fs::write(&claude_path, outdated.as_bytes()).expect("write CLAUDE.md");

    let outdated_check = run_in(dir.path(), &["agents", "check", "--into", "CLAUDE.md"]);
    assert_eq!(outdated_check.status.code(), Some(1));
    let outdated_stdout = stdout_text(&outdated_check);
    assert!(
        outdated_stdout.contains("CLAUDE.md:3: outdated agent rules block"),
        "stdout: {outdated_stdout}"
    );

    // 7. Install --into CLAUDE.md --yes replaces only between markers, keeping prefix & suffix byte-for-byte.
    let update = run_in(
        dir.path(),
        &["agents", "install", "--into", "CLAUDE.md", "--yes"],
    );
    assert!(update.status.success());
    let updated_bytes = fs::read(&claude_path).expect("read CLAUDE.md");
    assert!(
        updated_bytes.starts_with(claude_prefix.as_bytes()),
        "prefix bytes before <!-- todo:begin --> changed!"
    );
    assert!(
        updated_bytes.ends_with(claude_suffix.as_bytes()),
        "suffix bytes after <!-- todo:end --> changed!"
    );

    let recheck = run_in(dir.path(), &["agents", "check", "--into", "CLAUDE.md"]);
    assert!(recheck.status.success());
}

#[test]
fn init_creates_valid_todo_that_passes_check_and_refuses_overwrite() {
    let dir = TempDir::new().expect("tempdir");

    let out = run_in(dir.path(), &["init", "--title", "Sample Project"]);
    assert!(out.status.success(), "init failed: {}", stderr_text(&out));
    let stdout = stdout_text(&out);
    assert!(stdout.contains("<!-- todo:begin -->"));
    assert!(stdout.contains("<!-- todo:end -->"));

    let created = read_todo(dir.path());
    assert!(created.starts_with("<!-- todo-format: 3 -->"));
    assert!(created.contains("# Sample Project"));
    assert!(created.contains("<!-- todo:begin -->"));
    assert!(created.contains("<!-- todo:end -->"));
    assert!(created.contains("## Tasks"));

    // Created file must pass `todo check`.
    let check = run_in(dir.path(), &["check"]);
    assert!(
        check.status.success(),
        "check failed on newly initialized TODO.md: {}",
        stdout_text(&check)
    );

    // Modify TODO.md and verify `todo init` refuses and never overwrites it.
    let sentinel = "<!-- custom content -->\n";
    fs::write(dir.path().join("TODO.md"), sentinel).expect("write sentinel");

    let second = run_in(dir.path(), &["init", "--json"]);
    assert_eq!(second.status.code(), Some(4));
    let json: Value = parse_json(&second.stdout);
    assert_eq!(json["ok"], false);
    assert_eq!(json["error"]["code"], "UNSAFE_FILE");

    assert_eq!(read_todo(dir.path()), sentinel);
}

// Integration tests for `todo skill install` (T-054; R-AGENT-5).

#[test]
fn skill_install_writes_claude_skill_from_rules_text() {
    let dir = TempDir::new().unwrap();
    let skill_path = dir
        .path()
        .join(".claude")
        .join("skills")
        .join("todo")
        .join("SKILL.md");

    // The skill is in the folder of TODO.md, so there is a TODO.md (R-AGENT-5).
    let init = run_in(dir.path(), &["init"]);
    assert!(init.status.success());

    // Without --yes: does not create file.
    let preview = common::assert_todo_bin()
        .current_dir(dir.path())
        .args(["skill", "install"])
        .output()
        .unwrap();
    assert!(preview.status.success());
    assert!(!skill_path.exists());

    // With --yes: creates SKILL.md containing the same RULES_TEXT as `help agents`.
    let install = common::assert_todo_bin()
        .current_dir(dir.path())
        .args(["--json", "skill", "install", "--yes"])
        .output()
        .unwrap();
    assert!(install.status.success());
    let json: Value = parse_json(&install.stdout);
    assert_eq!(json["schema"], "todo.skill.v1");
    assert_eq!(json["data"]["applied"], true);
    assert_eq!(json["data"]["created"], true);

    let content = read_text(&skill_path);
    assert!(content.starts_with("---\nname: todo\n"), "{content}");
    assert!(
        content.contains(todo::agents::RULES_TEXT.trim()),
        "skill must contain built-in RULES_TEXT"
    );
}

// The project folder of the agent commands (`R-AGENT-3`): `agents check`, `agents install`,
// `skill install` and `hooks install` use the folder that holds `TODO.md`, whatever the current
// folder is (T-127).

#[test]
fn agent_commands_run_from_a_subfolder_write_to_the_folder_of_todo_md() {
    let tmp = TempDir::new().expect("tempdir");
    let project = tmp.path().join("project");
    let sub = project.join("src").join("deep");
    fs::create_dir_all(&sub).expect("subfolder");
    let init = run_in(&project, &["init"]);
    assert!(init.status.success(), "init failed: {}", stderr_text(&init));

    for args in [
        &["agents", "install", "--yes"][..],
        &["agents", "install", "--into", "CLAUDE.md", "--yes"][..],
        &["skill", "install", "--yes"][..],
        &["hooks", "install", "--yes"][..],
    ] {
        let out = run_in(&sub, args);
        assert!(
            out.status.success(),
            "{args:?} failed: {}",
            stderr_text(&out)
        );
    }

    assert!(project.join("AGENTS.md").is_file());
    assert!(project.join("CLAUDE.md").is_file());
    assert!(project.join(".claude/skills/todo/SKILL.md").is_file());
    assert!(project.join(".claude/settings.json").is_file());
    assert!(!sub.join("AGENTS.md").exists());
    assert!(!sub.join("CLAUDE.md").exists());
    assert!(!sub.join(".claude").exists());

    // The check reads the project's files from the subfolder as well.
    let current = run_in(&sub, &["agents", "check"]);
    assert!(current.status.success(), "{}", stdout_text(&current));

    fs::write(
        project.join("AGENTS.md"),
        "<!-- todo:begin -->\nold rules\n<!-- todo:end -->\n",
    )
    .expect("outdated AGENTS.md");
    let outdated = run_in(&sub, &["agents", "check"]);
    assert_eq!(outdated.status.code(), Some(1));
    let stdout = stdout_text(&outdated);
    assert!(
        stdout.contains("AGENTS.md:1: outdated agent rules block"),
        "{stdout}"
    );
}

#[test]
fn agent_commands_without_a_todo_md_stop_and_write_nothing_in_the_current_folder() {
    let tmp = TempDir::new().expect("tempdir");
    let folder = tmp.path().join("bare");
    fs::create_dir_all(&folder).expect("folder");

    // The explicit TODO.md does not exist, so there is no project folder to write to.
    for args in [
        &["agents", "install", "--yes"][..],
        &["skill", "install", "--yes"][..],
        &["hooks", "install", "--yes"][..],
    ] {
        let mut full = vec!["--file", "TODO.md"];
        full.extend_from_slice(args);
        let out = run_in(&folder, &full);
        assert!(!out.status.success(), "{args:?} should be refused");
    }

    assert!(!folder.join("AGENTS.md").exists());
    assert!(!folder.join(".claude").exists());
}
