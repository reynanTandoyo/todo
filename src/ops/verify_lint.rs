//! Reading a task's `verify` line before anyone runs it (T-291; R-CHECK-1): a check that can only
//! fail, because it runs in the wrong folder or names a file that is not there, is reported by
//! `todo check` as a warning. Nothing here runs a command, and a line the reader cannot follow is
//! left alone.

use std::path::Path;

/// File extensions of a test file that a `verify` line may name.
const TEST_EXTENSIONS: &[&str] = &["py", "dart", "js", "ts", "rs"];

/// Programs that run a script named on their command line (`node check.js`, `python tools/run.py`).
const INTERPRETERS: &[&str] = &["node", "python", "python3", "py", "ruby", "perl", "php"];

/// Interpreter flags that run code or a module instead of a script (`node -e`, `python -m`): a
/// line with one of them names no script.
const CODE_FLAGS: &[&str] = &[
    "-e",
    "-c",
    "-m",
    "-p",
    "-r",
    "--eval",
    "--print",
    "--require",
];

/// Interpreter flags whose value is the next word (`python -X dev tools/run.py`): the value is not
/// the script.
const VALUE_FLAGS: &[&str] = &["-X", "-W", "--import", "--loader"];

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
        let words: Vec<String> = segment.split_whitespace().map(unquote).collect();
        let tokens = without_cmd(&words);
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
        let name = program_name(program);
        // An option such as `pnpm --dir frame` changes the folder of this command only.
        let run_folder = run_folder(&name, tokens.get(1..).unwrap_or_default());
        let folder_known = run_folder != RunFolder::Unknown;
        let prefix = match run_folder {
            RunFolder::Below(folder) => join_relative(&prefix, &folder),
            RunFolder::Same | RunFolder::Unknown => prefix.clone(),
        };
        let work = base.join(&prefix);
        if INTERPRETERS.contains(&name.as_str())
            && let Some(script) = interpreter_script(tokens.get(1..).unwrap_or_default())
        {
            check_script(&name, script, &prefix, base, files, &mut problems);
        }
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
            } else if folder_known && is_test_file(token) {
                let path = token.split("::").next().unwrap_or(token);
                check_file(path, "test file", &prefix, base, files, &mut problems);
            }
        }
    }
    problems.dedup();
    problems
}

/// The folder a program works in, as far as its own options say (`R-CHECK-1`, GitHub issue 25).
#[derive(Debug, PartialEq, Eq)]
enum RunFolder {
    /// No option changes the folder.
    Same,
    /// An option names this folder, relative to the one the command starts in.
    Below(String),
    /// An option picks packages by name, so the folder cannot be read from the line.
    Unknown,
}

/// Reads the option of a package runner that changes the folder: `pnpm --dir` and `-C`,
/// `yarn --cwd`, `npm --prefix` and `uv --directory`. Words that belong to the program it starts
/// are not read. An option that picks packages (`pnpm --filter`, `npm --workspace`) gives
/// [`RunFolder::Unknown`].
fn run_folder(name: &str, args: &[String]) -> RunFolder {
    let (folder_options, package_options): (&[&str], &[&str]) = match name {
        "pnpm" => (
            &["--dir", "-C"],
            &[
                "--filter",
                "-F",
                "-r",
                "--recursive",
                "-w",
                "--workspace-root",
            ],
        ),
        "yarn" => (&["--cwd"], &[]),
        "npm" => (&["--prefix"], &["-w", "--workspace", "--workspaces"]),
        "uv" => (&["--directory"], &[]),
        _ => return RunFolder::Same,
    };
    // pnpm and yarn read their options only before the command; npm and uv also after it.
    let only_before_command = matches!(name, "pnpm" | "yarn");
    let mut folder = None;
    let mut command: Option<&str> = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if arg == "--" || is_test_file(arg) {
            break;
        }
        if !arg.starts_with('-') {
            if only_before_command {
                break;
            }
            command = command.or(Some(arg.as_str()));
            continue;
        }
        let (option, value) = match arg.split_once('=') {
            Some((option, value)) => (option, Some(value)),
            None => (arg.as_str(), None),
        };
        if package_options.contains(&option) {
            return RunFolder::Unknown;
        }
        if folder_options.contains(&option) {
            folder = value.or_else(|| args.next().map(String::as_str));
        }
    }
    match folder {
        // `npm exec` stays in the current folder, whatever `--prefix` says.
        Some(_) if name == "npm" && matches!(command, Some("exec" | "x")) => RunFolder::Same,
        Some(folder) => RunFolder::Below(folder.to_string()),
        None => RunFolder::Same,
    }
}

/// The words of a command without a leading `cmd /c`, so that the program it starts is read.
fn without_cmd(words: &[String]) -> &[String] {
    match words {
        [first, rest @ ..] if program_name(first) == "cmd" => {
            let options = rest.iter().take_while(|word| word.starts_with('/')).count();
            rest.get(options..).unwrap_or_default()
        }
        _ => words,
    }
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

/// Whether the shell that runs a `verify` line is PowerShell (`pwsh` or `powershell`). An empty
/// `verify_shell` means the built-in choice, which is PowerShell on Windows. The shell that runs a
/// verify line is chosen as in src/ops/verify.rs `spawn_shell` (R-CFG-2).
#[must_use]
pub fn runs_in_powershell(verify_shell: &[String]) -> bool {
    match verify_shell.first() {
        None => cfg!(windows),
        Some(program) => matches!(program_name(program).as_str(), "pwsh" | "powershell"),
    }
}

/// The reason a backtick in a `verify` line cannot work, when the line runs in PowerShell (where the
/// backtick is an escape character, so JavaScript or other code with backticks breaks). A hand
/// check and a line without a backtick are left alone.
#[must_use]
pub fn powershell_backtick(line: &str, powershell: bool) -> Option<String> {
    if !powershell || crate::ops::verify::is_manual(line) || !line.contains('`') {
        return None;
    }
    Some("the line runs in PowerShell, where the backtick escapes the next character; put code that needs backticks into a script file".to_string())
}

/// Every warning `todo check` gives for one `verify` line (`R-CHECK-1`), in this order: the
/// problems of the folder and the files, a line that is not a command, a backtick in a PowerShell
/// line and a long build (`verify_refuse`). `base`, `files` and the shell settings are as for
/// `verify_line_problems`. `check`, `add` and `set` print the same list.
#[must_use]
pub fn verify_line_warnings(
    line: &str,
    base: &Path,
    files: &[&str],
    verify_shell: &[String],
    verify_refuse: &[String],
) -> Vec<String> {
    let long = long_verify_pattern(line, verify_refuse).map(|pattern| {
        format!(
            "it matches the long-build pattern \"{pattern}\" (verify_refuse); done will refuse it"
        )
    });
    verify_line_problems(line, base, files)
        .into_iter()
        .chain(verify_line_unrunnable(line))
        .chain(powershell_backtick(line, runs_in_powershell(verify_shell)))
        .chain(long)
        .collect()
}

/// The script an interpreter runs: the first word of `args` that is not a flag. A flag that runs
/// code or a module (`CODE_FLAGS`, `--eval=`) means there is no script; a flag from `VALUE_FLAGS`
/// skips the word after it; any other flag is skipped.
fn interpreter_script(args: &[String]) -> Option<&str> {
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        if CODE_FLAGS.contains(&arg.as_str())
            || ["--eval=", "--print=", "--require="]
                .iter()
                .any(|prefix| arg.starts_with(*prefix))
        {
            return None;
        }
        if VALUE_FLAGS.contains(&arg.as_str()) {
            args.next();
        } else if !arg.starts_with('-') {
            return Some(arg.as_str());
        }
    }
    None
}

/// Adds a problem when the `script` an interpreter named `name` runs is not there (`R-CHECK-1`).
/// A script whose name holds a shell expansion is not checked, and a test file is left to
/// `check_file`. For `node`, a name without extension is found with `.js`, `.mjs`, `.cjs` or `.ts`.
fn check_script(
    name: &str,
    script: &str,
    prefix: &str,
    base: &Path,
    files: &[&str],
    problems: &mut Vec<String>,
) {
    if script.contains(['$', '*', '{', '`', '%']) || is_test_file(script) {
        return;
    }
    let relative = join_relative(prefix, script);
    let path = base.join(&relative);
    if path.is_file() || path.is_dir() || covered(&relative, files) {
        return;
    }
    if name == "node"
        && [".js", ".mjs", ".cjs", ".ts"]
            .iter()
            .any(|ext| base.join(format!("{relative}{ext}")).is_file())
    {
        return;
    }
    problems.push(format!(
        "{name} runs the script {relative}, which does not exist"
    ));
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

    /// A project with the test file `frame/src/a.test.ts`.
    fn frame() -> tempfile::TempDir {
        let tmp = tempfile::TempDir::new().unwrap();
        fs::create_dir_all(tmp.path().join("frame/src")).unwrap();
        fs::write(tmp.path().join("frame/src/a.test.ts"), "").unwrap();
        tmp
    }

    #[test]
    fn the_folder_option_of_a_package_runner_is_followed() {
        let tmp = frame();
        for line in [
            "pnpm --dir frame exec vitest run --project component src/a.test.ts",
            "pnpm -C frame exec vitest run src/a.test.ts",
            "pnpm --dir=frame exec vitest run src/a.test.ts",
            "pnpm --config.verify-deps-before-run=false --dir ./frame/ exec vitest run src/a.test.ts",
            "cmd /c pnpm --dir frame exec vitest run src/a.test.ts",
            "cmd /d /c \"pnpm --dir frame exec vitest run src/a.test.ts\"",
            "yarn --cwd frame vitest run src/a.test.ts",
            "npm --prefix frame run test -- src/a.test.ts",
            "npm run test --prefix frame -- src/a.test.ts",
            "uv --directory frame run pytest src/a.test.ts",
            "uv run --directory frame pytest src/a.test.ts",
            "cd frame && pnpm --dir src exec vitest run a.test.ts",
        ] {
            let found = verify_line_problems(line, tmp.path(), &[]);
            assert!(found.is_empty(), "{line}: {found:?}");
        }
    }

    #[test]
    fn a_missing_test_file_below_the_folder_option_is_reported_with_its_whole_path() {
        let tmp = frame();
        let line = "pnpm --dir frame exec vitest run src/b.test.ts";
        assert_eq!(
            verify_line_problems(line, tmp.path(), &[]),
            vec!["the test file frame/src/b.test.ts does not exist"]
        );
        for files in ["frame/src/b.test.ts", "frame/src/"] {
            let found = verify_line_problems(line, tmp.path(), &[files]);
            assert!(found.is_empty(), "{files}: {found:?}");
        }
        // The same name in another folder is not this file.
        let found = verify_line_problems(line, tmp.path(), &["src/b.test.ts"]);
        assert_eq!(found.len(), 1, "{found:?}");
    }

    #[test]
    fn words_of_the_started_program_do_not_change_the_folder() {
        let tmp = frame();
        for line in [
            "pnpm exec vitest --dir frame src/a.test.ts",
            "yarn vitest --cwd frame src/a.test.ts",
            "npm --prefix frame exec vitest src/a.test.ts",
            "npm run test -- --prefix frame src/a.test.ts",
            "uv run --project frame pytest src/a.test.ts",
        ] {
            assert_eq!(
                verify_line_problems(line, tmp.path(), &[]),
                vec!["the test file src/a.test.ts does not exist"],
                "{line}"
            );
        }
    }

    #[test]
    fn the_folder_option_counts_for_one_command_only() {
        let tmp = frame();
        let found = verify_line_problems(
            "pnpm --dir frame exec vitest run src/a.test.ts && vitest run src/a.test.ts",
            tmp.path(),
            &[],
        );
        assert_eq!(found, vec!["the test file src/a.test.ts does not exist"]);
    }

    #[test]
    fn a_command_for_packages_chosen_by_name_is_left_alone() {
        let tmp = frame();
        for line in [
            "pnpm --filter frame exec vitest run src/z.test.ts",
            "pnpm --filter=frame exec vitest run src/z.test.ts",
            "pnpm -r exec vitest run src/z.test.ts",
            "npm run test -w frame -- src/z.test.ts",
            "npm run test --workspace=frame -- src/z.test.ts",
        ] {
            let found = verify_line_problems(line, tmp.path(), &[]);
            assert!(found.is_empty(), "{line}: {found:?}");
        }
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

    #[test]
    fn a_node_script_that_is_not_there_is_reported() {
        let tmp = project();
        let found = verify_line_problems("node check from the last step", tmp.path(), &[]);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].contains("node runs the script check, which does not exist"),
            "{found:?}"
        );
    }

    #[test]
    fn a_node_script_found_with_a_js_ending_is_fine() {
        let tmp = project();
        fs::write(tmp.path().join("check.js"), "").unwrap();
        let found = verify_line_problems("node check from the last step", tmp.path(), &[]);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn a_line_with_a_code_or_module_flag_names_no_script() {
        let tmp = project();
        for line in ["python -m pytest", "node -e \"1\"", "node --test"] {
            let found = verify_line_problems(line, tmp.path(), &[]);
            assert!(found.is_empty(), "{line}: {found:?}");
        }
    }

    #[test]
    fn a_value_flag_is_skipped_with_its_value() {
        let tmp = project();
        fs::create_dir_all(tmp.path().join("tools")).unwrap();
        fs::write(tmp.path().join("tools/run.py"), "").unwrap();
        let found = verify_line_problems("python -X dev tools/run.py", tmp.path(), &[]);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn a_script_the_task_creates_is_fine() {
        let tmp = project();
        let found = verify_line_problems("python tools/gen.py", tmp.path(), &["tools/gen.py"]);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn a_missing_test_script_is_reported_as_a_test_file() {
        let tmp = project();
        let found = verify_line_problems("node test/a.test.js", tmp.path(), &[]);
        assert_eq!(found, vec!["the test file test/a.test.js does not exist"]);
    }

    #[test]
    fn a_backtick_is_reported_only_where_powershell_runs_the_line() {
        assert!(powershell_backtick("node -e `x`", true).is_some());
        assert!(powershell_backtick("node -e `x`", false).is_none());
        assert!(powershell_backtick("manual: check `x`", true).is_none());
        assert!(powershell_backtick("node -e 'x'", true).is_none());
    }

    #[test]
    fn the_shell_that_runs_a_line_is_recognised() {
        let shell = |words: &[&str]| {
            words
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<String>>()
        };
        assert_eq!(runs_in_powershell(&[]), cfg!(windows));
        assert!(runs_in_powershell(&shell(&["pwsh", "-Command"])));
        assert!(runs_in_powershell(&shell(&["C:/Tools/PowerShell.exe"])));
        assert!(!runs_in_powershell(&shell(&["bash", "-c"])));
    }
}
