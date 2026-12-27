//! CLI integration tests for what every command shares (T-004, T-005; TEST-8): the overview, the help,
//! the global options, the version, UTF-8 output and the shell completions.

mod common;

use common::{assert_todo, parse_json, run_in, stderr_text, stdout_text};
use predicates::prelude::*;
use std::fs;
use std::process::Stdio;
use tempfile::TempDir;

#[test]
fn no_args_prints_overview_and_exits_zero() {
    let home = TempDir::new().unwrap();
    assert_todo(home.path())
        .assert()
        .success()
        .stdout(predicate::str::contains("todo "))
        .stdout(predicate::str::contains("Commands:"))
        .stdout(predicate::str::contains("help"));
}

#[test]
fn version_flag_prints_version() {
    let home = TempDir::new().unwrap();
    assert_todo(home.path())
        .arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::contains(env!("CARGO_PKG_VERSION")))
        .stdout(predicate::str::contains(env!("TODO_GIT_COMMIT")));

    let json_out = assert_todo(home.path())
        .args(["--version", "--json"])
        .output()
        .unwrap();
    assert!(json_out.status.success());
    let parsed: serde_json::Value = parse_json(&json_out.stdout);
    assert_eq!(parsed["schema"], "todo.version.v1");
    assert_eq!(parsed["data"]["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(parsed["data"]["commit"], env!("TODO_GIT_COMMIT"));
}

#[test]
fn help_lists_every_registered_command() {
    let home = TempDir::new().unwrap();
    let output = assert_todo(home.path()).arg("help").output().unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    for meta in todo::cli::COMMANDS {
        assert!(
            stdout.contains(meta.name),
            "help output missing registered command `{}`:\n{stdout}",
            meta.name
        );
    }
}

#[test]
fn help_command_explains_with_examples() {
    let home = TempDir::new().unwrap();
    assert_todo(home.path())
        .args(["help", "help"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Examples:"))
        .stdout(predicate::str::contains("todo help"));
}

#[test]
fn unknown_help_topic_exits_2() {
    let home = TempDir::new().unwrap();
    assert_todo(home.path())
        .args(["help", "nonexistent"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("unknown help topic"));
}

#[test]
fn invalid_agent_flag_and_env_exit_2() {
    let home = TempDir::new().unwrap();
    assert_todo(home.path())
        .args(["--agent", "bad name!", "help"])
        .assert()
        .code(2)
        .stderr(predicate::str::contains("invalid agent name"));

    assert_todo(home.path())
        .env("TODO_AGENT", "bad/agent")
        .arg("help")
        .assert()
        .code(2)
        .stderr(predicate::str::contains("invalid agent name"));
}

#[test]
fn valid_global_options_are_accepted() {
    let home = TempDir::new().unwrap();
    assert_todo(home.path())
        .args([
            "--file",
            "custom/TODO.md",
            "--agent",
            "agent-1_ok.2",
            "--dry-run",
            "--yes",
            "--force",
            "help",
        ])
        .assert()
        .success();
}

#[test]
fn json_overview_and_error_envelopes_match_snapshots() {
    let home = TempDir::new().unwrap();

    let ok_out = assert_todo(home.path()).arg("--json").output().unwrap();
    assert!(ok_out.status.success());
    let ok_json: serde_json::Value = parse_json(&ok_out.stdout);
    insta::assert_json_snapshot!("cli_overview_json", ok_json);

    let err_out = assert_todo(home.path())
        .args(["--json", "help", "nonexistent"])
        .output()
        .unwrap();
    assert_eq!(err_out.status.code(), Some(2));
    assert!(err_out.stderr.is_empty());
    let err_json: serde_json::Value = parse_json(&err_out.stdout);
    insta::assert_json_snapshot!("cli_help_unknown_json", err_json);
}

#[test]
fn closed_pipe_exits_zero() {
    let home = TempDir::new().unwrap();
    let mut child = common::todo_bin()
        .arg("--help")
        .env("HOME", home.path())
        .env("APPDATA", home.path())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();

    // Close the read end of stdout immediately.
    drop(child.stdout.take());
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(0));
}

#[test]
fn help_agents_prints_builtin_rules_text() {
    let home = TempDir::new().unwrap();
    let out = assert_todo(home.path())
        .args(["help", "agents"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        todo::agents::RULES_TEXT
    );

    let json_out = assert_todo(home.path())
        .args(["--json", "help", "agents"])
        .output()
        .unwrap();
    assert!(json_out.status.success());
    let parsed: serde_json::Value = parse_json(&json_out.stdout);
    assert_eq!(parsed["schema"], "todo.help.v1");
    assert_eq!(parsed["ok"], true);
    assert_eq!(parsed["data"]["topic"], "agents");
    assert_eq!(parsed["data"]["rules"], todo::agents::RULES_TEXT);
}

// CLI tests for `todo version`, the same answer as `todo --version` (REL-7; GitHub issue 10).

#[test]
fn version_prints_what_dash_dash_version_prints() {
    let tmp = TempDir::new().unwrap();
    let out = run_in(tmp.path(), &["version"]);
    assert!(out.status.success(), "{}", stderr_text(&out));
    let flag = run_in(tmp.path(), &["--version"]);
    assert_eq!(stdout_text(&out), stdout_text(&flag));
    assert!(
        stdout_text(&out).starts_with("todo "),
        "{}",
        stdout_text(&out)
    );
}

#[test]
fn version_json_carries_the_version_and_the_commit() {
    let tmp = TempDir::new().unwrap();
    let out = run_in(tmp.path(), &["version", "--json"]);
    assert!(out.status.success(), "{}", stderr_text(&out));
    let json = parse_json(&out.stdout);
    assert_eq!(json["schema"], "todo.version.v1");
    assert_eq!(json["data"]["version"], env!("CARGO_PKG_VERSION"));
    assert!(json["data"]["commit"].is_string(), "{json}");
}

// Automated tests that piped `todo` output is valid UTF-8 (`R-OUT-6`, T-006).

#[test]
fn piped_output_is_utf8_with_middot_emdash_and_japanese_text() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let work = tmp.path().join("work");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&work).unwrap();

    let fixture = "<!-- TEST FIXTURE: invented data, not a real task list -->\n\
## Now\n\n\
### T-001 · 日本語タスク · 確認 — テスト\n\
- status: open\n\
- owner: —\n\
- priority: P1 · type: feature · area: cli\n\
- note (2026-11-15, alice): メモ — UTF-8 テスト\n";
    fs::write(work.join("TODO.md"), fixture.as_bytes()).unwrap();

    // `todo list` piped output
    let list_out = common::run_todo(&home, &work, &["list", "--wide"], &[]).unwrap();
    assert!(list_out.status.success());
    let list_str = std::str::from_utf8(&list_out.stdout).expect("list stdout must be valid UTF-8");
    assert!(list_str.contains('\u{00b7}'), "missing middot: {list_str}");
    assert!(list_str.contains('\u{2014}'), "missing em-dash: {list_str}");
    assert!(
        list_str.contains("日本語タスク"),
        "missing Japanese text: {list_str}"
    );

    // `todo show` piped output
    let show_out = common::run_todo(&home, &work, &["show", "T-001"], &[]).unwrap();
    assert!(show_out.status.success());
    let show_str = std::str::from_utf8(&show_out.stdout).expect("show stdout must be valid UTF-8");
    assert!(show_str.contains("T-001 · 日本語タスク · 確認 — テスト"));
    assert!(show_str.contains("- owner: —"));
    assert!(show_str.contains("メモ — UTF-8 テスト"));

    // `todo --json list` piped output
    let json_out = common::run_todo(&home, &work, &["--json", "list"], &[]).unwrap();
    assert!(json_out.status.success());
    let json_str = std::str::from_utf8(&json_out.stdout).expect("json stdout must be valid UTF-8");
    let parsed: serde_json::Value = serde_json::from_str(json_str).unwrap();
    assert_eq!(
        parsed["data"]["tasks"][0]["title"],
        "日本語タスク · 確認 — テスト"
    );
}

// Integration tests for `todo completions <shell>` (T-079; R-OUT-10).

fn completions(shell: &str) -> std::process::Output {
    let home = TempDir::new().unwrap();
    assert_todo(home.path())
        .current_dir(home.path())
        .args(["completions", shell])
        .output()
        .unwrap()
}

#[test]
fn every_shell_gets_a_script_that_knows_the_commands() {
    let markers = [
        (
            "powershell",
            "Register-ArgumentCompleter -Native -CommandName 'todo'",
        ),
        ("bash", "complete -F _todo"),
        ("zsh", "#compdef todo"),
        ("fish", "complete -c todo"),
        ("elvish", "edit:completion:arg-completer[todo]"),
    ];
    for (shell, marker) in markers {
        let out = completions(shell);
        assert!(out.status.success(), "{shell}: {}", stderr_text(&out));
        let script = String::from_utf8(out.stdout).unwrap();
        assert!(
            script.contains(marker),
            "{shell}: marker {marker:?} missing"
        );
        for word in [
            "claim",
            "release",
            "import",
            "completions",
            "session",
            "agent",
        ] {
            assert!(script.contains(word), "{shell}: {word} missing");
        }
        // Hidden commands are not offered.
        assert!(
            !script.contains("session-end"),
            "{shell} lists a hidden command"
        );
    }
}

#[test]
fn unknown_shell_is_a_usage_error() {
    let out = completions("cmd");
    assert_eq!(out.status.code(), Some(2), "{}", stderr_text(&out));
    let out = completions("");
    assert_eq!(out.status.code(), Some(2));
}

#[test]
fn json_output_wraps_the_script() {
    let home = TempDir::new().unwrap();
    let out = assert_todo(home.path())
        .current_dir(home.path())
        .args(["--json", "completions", "powershell"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let json = parse_json(&out.stdout);
    assert_eq!(json["schema"], "todo.completions.v1");
    assert_eq!(json["data"]["shell"], "powershell");
    assert!(
        json["data"]["script"]
            .as_str()
            .unwrap()
            .contains("Register-ArgumentCompleter")
    );
}

/// The PowerShell script loaded the documented way completes command names (Windows only; skipped
/// when `powershell.exe` is missing).
#[cfg(windows)]
#[test]
fn powershell_profile_line_completes_commands_and_options() {
    let exe = std::path::Path::new(env!("CARGO_BIN_EXE_todo"));
    // The test binary has a hashed name; copy it to `todo.exe` in a temp folder so that the
    // completer, which is registered for `todo`, matches.
    let tmp = TempDir::new().unwrap();
    std::fs::copy(exe, tmp.path().join("todo.exe")).unwrap();
    let script = "todo completions powershell | Out-String | Invoke-Expression; \
        (TabExpansion2 'todo cla' 8).CompletionMatches.CompletionText; \
        (TabExpansion2 'todo release --ses' 18).CompletionMatches.CompletionText";
    let path = format!(
        "{};{}",
        tmp.path().display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let mut shell = std::process::Command::new("powershell.exe");
    common::clear_todo_environment(&mut shell);
    let Ok(out) = shell
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .env("PATH", path)
        .output()
    else {
        return;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.lines().any(|l| l.trim() == "claim"),
        "{text}\n{}",
        stderr_text(&out)
    );
    assert!(text.lines().any(|l| l.trim() == "--session"), "{text}");
}
