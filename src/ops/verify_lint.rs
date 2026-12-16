//! Reading a task's `verify` line before anyone runs it (T-291; R-CHECK-1): a check that can only
//! fail, because it runs in the wrong folder or names a file that is not there, is reported by
//! `todo check` as a warning. Nothing here runs a command, and a line the reader cannot follow is
//! left alone.

use std::path::Path;

/// File extensions of a test file that a `verify` line may name.
const TEST_EXTENSIONS: &[&str] = &["py", "dart", "js", "ts", "rs"];

/// The reasons a `verify` line cannot work, each in one sentence.
///
/// `base` is the folder where the line runs (the folder of `TODO.md`). `files` is the task's
/// `files` entries: a file named there is not reported as missing, since the task creates it.
#[must_use]
pub fn verify_line_problems(line: &str, base: &Path, files: &[&str]) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    // The folder the next command runs in, with its path from `base` as written.
    let mut prefix = String::new();
    for segment in line.split("&&").flat_map(|part| part.split(';')) {
        let tokens: Vec<String> = segment.split_whitespace().map(unquote).collect();
        let Some(program) = tokens.first() else {
            continue;
        };
        if program == "cd" {
            if let Some(target) = tokens.get(1).filter(|t| !t.starts_with('-')) {
                let next = join_relative(&prefix, target);
                if !covered(&next, files) && !base.join(&next).is_dir() {
                    problems.push(format!("cd goes to {next}, which does not exist"));
                }
                prefix = next;
            }
            continue;
        }
        let work = base.join(&prefix);
        let name = program_name(program);
        if matches!(name.as_str(), "flutter" | "dart")
            && !work.join("pubspec.yaml").is_file()
            && !covered(&join_relative(&prefix, "pubspec.yaml"), files)
        {
            problems.push(format!(
                "{name} runs in {}, which has no pubspec.yaml; cd into the folder of the project first",
                folder_text(&prefix)
            ));
        }
        let mut tokens = tokens.iter().skip(1);
        while let Some(token) = tokens.next() {
            if let Some(path) = token.strip_prefix("--manifest-path=") {
                check_file(path, "manifest", &prefix, base, files, &mut problems);
            } else if token == "--manifest-path" {
                if let Some(path) = tokens.next() {
                    check_file(path, "manifest", &prefix, base, files, &mut problems);
                }
            } else if is_test_file(token) {
                let path = token.split("::").next().unwrap_or(token);
                check_file(path, "test file", &prefix, base, files, &mut problems);
            }
        }
    }
    problems.dedup();
    problems
}

/// Words that start a shell command although no program of that name is on `PATH`: builtins and
/// keywords of `sh` and PowerShell, in lower case.
const SHELL_WORDS: &[&str] = &[
    "cd",
    "echo",
    "exit",
    "set",
    "export",
    "test",
    "true",
    "false",
    "pwd",
    "if",
    "for",
    "while",
    "foreach",
    "switch",
    "try",
    "function",
    "exec",
    "source",
    "unset",
    "eval",
    "read",
    "wait",
    "sleep",
    "type",
    "ls",
    "dir",
    "cat",
    "rm",
    "cp",
    "mv",
    "mkdir",
    "rmdir",
    "cls",
    "clear",
    "where",
    "which",
    "command",
    "alias",
    "ver",
    "call",
    "start",
    "del",
    "copy",
    "move",
    "ren",
    "select-string",
    "sort",
    "sort-object",
    "foreach-object",
    "where-object",
    "measure-object",
];

/// Splits a `verify` line into its commands at `;`, `&&`, `||` and `|` outside quotes.
fn split_segments(line: &str) -> Vec<&str> {
    let mut segments = Vec::new();
    let mut quote: Option<char> = None;
    let mut start = 0;
    let bytes = line.char_indices().collect::<Vec<_>>();
    let mut i = 0;
    while i < bytes.len() {
        let (pos, c) = bytes[i];
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None if c == '"' || c == '\'' => quote = Some(c),
            None if c == ';'
                || c == '|'
                || (c == '&' && bytes.get(i + 1).is_some_and(|n| n.1 == '&')) =>
            {
                segments.push(&line[start..pos]);
                // `&&` and `||` are two characters.
                if bytes.get(i + 1).is_some_and(|n| n.1 == c) {
                    i += 1;
                }
                start = bytes.get(i + 1).map_or(line.len(), |n| n.0);
            }
            None => {}
        }
        i += 1;
    }
    segments.push(&line[start..]);
    segments
}

/// Whether a segment reads like a sentence and not like a command: at least three words, and none
/// of them is a flag or looks like a path, a variable, an assignment or other shell syntax (a
/// trailing `.`, `,`, `:` or `!` of a sentence does not count). A program that is not installed on
/// this PC, such as `flutter test`, is not prose: `todo check` must not depend on what is installed.
fn looks_like_prose(segment: &str) -> bool {
    let words: Vec<&str> = segment.split_whitespace().collect();
    words.len() >= 3
        && words.iter().all(|word| {
            let word = word.trim_end_matches(['.', ',', ':', '!', '?']);
            !word.starts_with('-')
                && !word.contains([
                    '/', '\\', '.', ':', '=', '$', '(', ')', '[', ']', '{', '}', '*', '<', '>',
                ])
        })
}

/// Whether `word`, the first word of a command, names something a shell can start: a builtin, a
/// path, a variable, an assignment, a PowerShell cmdlet (`Verb-Noun`), or a program on `PATH`.
fn is_startable(word: &str) -> bool {
    let lower = word.to_ascii_lowercase();
    if SHELL_WORDS.contains(&lower.as_str())
        || word.starts_with(['$', '(', '{', '&', '.', '!', '[', '@', '~'])
        || word.contains(['/', '\\', '='])
    {
        return true;
    }
    // A PowerShell cmdlet: `Write-Output`, `Set-Content`.
    if word.split_once('-').is_some_and(|(verb, noun)| {
        !verb.is_empty()
            && !noun.is_empty()
            && verb.chars().all(char::is_alphabetic)
            && noun.chars().all(char::is_alphanumeric)
            && verb.chars().next().is_some_and(char::is_uppercase)
    }) {
        return true;
    }
    on_path(word)
}

/// Whether a program called `name` is in a folder of `PATH` (with each ending of `PATHEXT` on
/// Windows).
fn on_path(name: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        // Without PATH nothing can be said; the line is left alone.
        return true;
    };
    let endings: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".to_string())
            .split(';')
            .map(str::to_ascii_lowercase)
            .collect()
    } else {
        Vec::new()
    };
    std::env::split_paths(&path).any(|dir| {
        if dir.join(name).is_file() {
            return true;
        }
        endings
            .iter()
            .any(|ending| dir.join(format!("{name}{ending}")).is_file())
    })
}

/// The reasons a `verify` line is not a command that a shell can start (`R-CHECK-1`, GitHub issues
/// 6 and 7): a command reads like a sentence (three or more plain words) and its first word is not a
/// builtin, a path or a program on `PATH`; or the line chains a command with such plain text, such
/// as `pnpm build; manual live checklist above`. A missing program with real arguments is not
/// reported, since it depends on what is installed. A line
/// that is a hand check (starts with `manual`) is left alone. Nothing runs.
#[must_use]
pub fn verify_line_unrunnable(line: &str) -> Vec<String> {
    if crate::ops::verify::is_manual(line) || line.trim().is_empty() {
        return Vec::new();
    }
    let mut problems = Vec::new();
    let mut ran_a_command = false;
    for segment in split_segments(line) {
        let text = segment.trim();
        let Some(word) = text.split_whitespace().next().map(unquote) else {
            continue;
        };
        // A program that is not installed here is still a command; only prose is not one.
        if is_startable(&word) || !looks_like_prose(text) {
            ran_a_command = true;
            continue;
        }
        let shown: String = text.chars().take(40).collect();
        if ran_a_command {
            problems.push(format!(
                "the line chains a command with plain text ({shown}); {word} is not a command"
            ));
        } else {
            problems.push(format!(
                "{word} is not a command: it is no shell builtin, no path and no program on PATH, so the line may be a note (start a hand check with manual)"
            ));
        }
    }
    problems
}

/// The first of `patterns` that occurs in the `verify` line, compared in lower case: a line that
/// starts a long build or an install (`verify_refuse`, `R-VERIFY-8`). A hand check never matches.
#[must_use]
pub fn long_verify_pattern<'a>(line: &str, patterns: &'a [String]) -> Option<&'a str> {
    if crate::ops::verify::is_manual(line) {
        return None;
    }
    let lower = line.to_lowercase();
    patterns
        .iter()
        .map(String::as_str)
        .find(|pattern| !pattern.is_empty() && lower.contains(&pattern.to_lowercase()))
}

/// Adds a problem when `path` (relative to the folder the command runs in) is not a file and the
/// task's `files` do not name it.
fn check_file(
    path: &str,
    what: &str,
    prefix: &str,
    base: &Path,
    files: &[&str],
    problems: &mut Vec<String>,
) {
    let relative = join_relative(prefix, path);
    if base.join(&relative).is_file() || covered(&relative, files) {
        return;
    }
    problems.push(format!("the {what} {relative} does not exist"));
}

/// Whether `token` looks like the path of a test file: a known extension, optionally followed by
/// a `::test` selector, and nothing a shell would expand.
fn is_test_file(token: &str) -> bool {
    if token.starts_with('-') || token.contains(['*', '$', '{', '`', '%']) {
        return false;
    }
    let path = token.split("::").next().unwrap_or(token);
    Path::new(path)
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| TEST_EXTENSIONS.contains(&ext))
}

/// `path` below the folder `prefix`, with `/` separators and no leading `./`. An absolute path
/// stays as it is.
fn join_relative(prefix: &str, path: &str) -> String {
    let path = path.replace('\\', "/");
    let path = path.trim_start_matches("./");
    if prefix.is_empty() || Path::new(path).is_absolute() {
        path.to_string()
    } else {
        format!("{}/{path}", prefix.trim_end_matches('/'))
    }
}

/// Whether the task's `files` name `path`, or a folder that holds it.
fn covered(path: &str, files: &[&str]) -> bool {
    files.iter().any(|entry| {
        let entry = entry.replace('\\', "/");
        let entry = entry.trim_start_matches("./");
        let path = path.trim_end_matches('/');
        if let Some(folder) = entry.strip_suffix('/') {
            path == folder || path.starts_with(&format!("{folder}/"))
        } else {
            path == entry || path.starts_with(&format!("{entry}/"))
        }
    })
}

/// The folder in words: `the folder of TODO.md`, or its path.
fn folder_text(prefix: &str) -> String {
    if prefix.is_empty() {
        "the folder of TODO.md".to_string()
    } else {
        prefix.to_string()
    }
}

/// A token without one pair of quotes around it.
fn unquote(token: &str) -> String {
    let trimmed = token.trim_matches(|c| c == '"' || c == '\'');
    trimmed.to_string()
}

/// The command's name: the file name without folder, case or `.exe`/`.cmd`/`.bat` ending.
fn program_name(program: &str) -> String {
    let file = program.rsplit(['/', '\\']).next().unwrap_or(program);
    let lower = file.to_ascii_lowercase();
    ["exe", "cmd", "bat"]
        .iter()
        .find_map(|ext| lower.strip_suffix(&format!(".{ext}")))
        .map_or(lower.clone(), ToString::to_string)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    fn project() -> tempfile::TempDir {
        let tmp = tempfile::TempDir::new().unwrap();
        fs::create_dir_all(tmp.path().join("app/test")).unwrap();
        fs::write(tmp.path().join("app/pubspec.yaml"), "name: x\n").unwrap();
        fs::write(tmp.path().join("app/test/a_test.dart"), "").unwrap();
        fs::write(tmp.path().join("Cargo.toml"), "").unwrap();
        tmp
    }

    #[test]
    fn flutter_outside_a_project_folder_is_reported() {
        let tmp = project();
        let found = verify_line_problems("flutter test test/a_test.dart", tmp.path(), &[]);
        assert!(
            found.iter().any(|p| p.contains("no pubspec.yaml")),
            "{found:?}"
        );
    }

    #[test]
    fn flutter_after_cd_into_the_project_folder_is_fine() {
        let tmp = project();
        let found =
            verify_line_problems("cd app && flutter test test/a_test.dart", tmp.path(), &[]);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn a_missing_test_file_is_reported_unless_the_task_creates_it() {
        let tmp = project();
        let line = "cd app && flutter test test/b_test.dart";
        let found = verify_line_problems(line, tmp.path(), &[]);
        assert!(
            found.iter().any(|p| p.contains("app/test/b_test.dart")),
            "{found:?}"
        );
        let created = verify_line_problems(line, tmp.path(), &["app/test/b_test.dart"]);
        assert!(created.is_empty(), "{created:?}");
        let folder = verify_line_problems(line, tmp.path(), &["app/test/"]);
        assert!(folder.is_empty(), "{folder:?}");
    }

    #[test]
    fn a_pytest_selector_and_options_are_not_file_names() {
        let tmp = project();
        let found = verify_line_problems("uv run pytest -q -k slow", tmp.path(), &[]);
        assert!(found.is_empty(), "{found:?}");
        let found = verify_line_problems("uv run pytest tests/x.py::test_a -q", tmp.path(), &[]);
        assert_eq!(found, vec!["the test file tests/x.py does not exist"]);
    }

    #[test]
    fn a_missing_manifest_is_reported() {
        let tmp = project();
        let found = verify_line_problems(
            "cargo test --manifest-path crates/y/Cargo.toml",
            tmp.path(),
            &[],
        );
        assert_eq!(
            found,
            vec!["the manifest crates/y/Cargo.toml does not exist"]
        );
        let ok = verify_line_problems("cargo test --manifest-path=Cargo.toml", tmp.path(), &[]);
        assert!(ok.is_empty(), "{ok:?}");
    }

    #[test]
    fn a_cd_into_a_missing_folder_is_reported() {
        let tmp = project();
        let found = verify_line_problems("cd nowhere && cargo test", tmp.path(), &[]);
        assert_eq!(found, vec!["cd goes to nowhere, which does not exist"]);
    }

    #[test]
    fn free_text_is_not_a_command() {
        let problems = verify_line_unrunnable("Please look at the screen with care.");
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].starts_with("Please is not a command"),
            "{problems:?}"
        );
    }

    #[test]
    fn a_command_chained_with_plain_text_is_reported() {
        let problems =
            verify_line_unrunnable("cargo --version; Afterwards read the live checklist above");
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(
            problems[0].contains("chains a command with plain text"),
            "{problems:?}"
        );
    }

    #[test]
    fn real_commands_builtins_paths_and_hand_checks_are_left_alone() {
        for line in [
            "cargo test --all-features",
            "echo hi && cargo --version",
            "cd sub; cargo --version",
            "./run-checks.sh",
            "Write-Output 'a; b'; exit 1",
            "FOO=1 cargo --version",
            "manual: look at the screen",
            "Manual on the installed app",
            "cargo --version | cargo --version",
            "",
        ] {
            assert!(
                verify_line_unrunnable(line).is_empty(),
                "{line}: {:?}",
                verify_line_unrunnable(line)
            );
        }
    }

    #[test]
    fn segments_split_outside_quotes_only() {
        assert_eq!(
            split_segments("a; b && c || d | e"),
            vec!["a", " b ", " c ", " d ", " e"]
        );
        assert_eq!(
            split_segments("echo \"a; b\"; c"),
            vec!["echo \"a; b\"", " c"]
        );
    }

    #[test]
    fn a_program_that_is_not_installed_is_not_prose() {
        for line in [
            "flutter test test/a_test.dart",
            "vitest run",
            "notinstalled-tool --flag x",
        ] {
            assert!(verify_line_unrunnable(line).is_empty(), "{line}");
        }
    }
}
