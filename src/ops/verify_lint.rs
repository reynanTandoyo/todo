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
}
