//! What `done --commit` asks git (R-SCOPE-2, NFR-5): whether the folder of `TODO.md` is inside a
//! repository, and which files a commit changed. Git runs before the write lock is taken; the answer
//! is checked against the task's `files` under the lock (`ops::scope::check_done_commit`).
//!
//! git is used only when it is on `PATH`. Without it, or outside a repository, the answer is
//! [`CommitScope::NoGit`] and nothing is checked.

use std::collections::HashMap;
use std::io::ErrorKind;
use std::path::Path;
use std::process::Command;

use crate::doc::{IdConfig, TaskId};
use crate::error::{ErrorCode, Result, TodoError};
use crate::ops::config::OpsConfig;
use crate::ops::scope::{CommitScope, path_in_scope, same_path};

/// A file of the folder that the commits of a task do not hold (R-SCOPE-3). `later_commit` is the
/// short hash of the newest later commit that changed the file, when the file is as `HEAD` holds it
/// (R-SCOPE-8); it is `None` when the file has uncommitted changes, or when no commit names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Uncommitted {
    pub path: String,
    pub later_commit: Option<String>,
}

/// Runs `git <args>` in `dir`; its standard output when git ran and succeeded, otherwise `None`.
fn git_stdout(dir: Option<&Path>, args: &[&str]) -> Option<Vec<u8>> {
    let mut cmd = Command::new("git");
    if let Some(d) = dir {
        cmd.current_dir(d);
    }
    let output = cmd.args(args).output().ok()?;
    output.status.success().then_some(output.stdout)
}

/// Whether git can tell about the folder `dir`: git runs there and the folder is inside a repository.
#[must_use]
pub fn in_git_repository(dir: Option<&Path>) -> bool {
    git_stdout(dir, &["rev-parse", "--git-dir"]).is_some()
}

/// The file name of `todo_file`, such as `TODO.md`; empty when it has none.
fn todo_file_name(todo_file: &Path) -> String {
    todo_file
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// What `done` needs from git before the lock for the commits of a task (R-SCOPE-2, R-SCOPE-8): the
/// files that all of `commits` changed, each once, in the order found. `TODO.md`, the archive file and
/// every file that `always_in_scope` covers (R-SCOPE-11) are left out. Without git in the folder of
/// `todo_file` the answer is [`CommitScope::NoGit`]; without a commit, [`CommitScope::NoCommit`].
pub fn scope_of_commits(
    todo_file: &Path,
    cfg: &OpsConfig,
    commits: &[String],
) -> Result<CommitScope> {
    let folder = todo_file.parent().filter(|p| !p.as_os_str().is_empty());
    if !in_git_repository(folder) {
        return Ok(CommitScope::NoGit);
    }
    if commits.is_empty() {
        return Ok(CommitScope::NoCommit);
    }
    let todo_name = todo_file_name(todo_file);
    let mut files: Vec<String> = Vec::new();
    for commit in commits {
        for path in changed_files(folder, commit)? {
            let always_allowed = same_path(&path, &todo_name)
                || same_path(&path, &cfg.archive_file)
                || path_in_scope(&cfg.always_in_scope, &path);
            if !always_allowed && !files.contains(&path) {
                files.push(path);
            }
        }
    }
    Ok(CommitScope::Changed {
        commits: commits.to_vec(),
        files,
    })
}

/// The files that `commit` changed compared with its first parent (for a root commit, the files it
/// added). Both paths of a rename count. The paths are relative to the folder `dir`, with `/`
/// separators; a path outside that folder starts with `../`.
pub fn changed_files(dir: Option<&Path>, commit: &str) -> Result<Vec<String>> {
    let unreadable = || {
        TodoError::new(
            ErrorCode::BadValue,
            format!("could not list the files of git commit '{commit}'"),
        )
    };
    // The same refusal as `done` gives for a commit git does not know (`R-WRITE-4`).
    let unknown = || {
        TodoError::new(
            ErrorCode::BadValue,
            format!("unknown git commit '{commit}'"),
        )
    };
    if commit.starts_with('-') {
        return Err(unknown());
    }
    let prefix = git_stdout(dir, &["rev-parse", "--show-prefix"]).ok_or_else(unreadable)?;
    let prefix = String::from_utf8_lossy(&prefix)
        .trim_end_matches(['\r', '\n'])
        .to_string();
    // `commit` then its parents; the first parent is the second word.
    let parents =
        git_stdout(dir, &["rev-list", "--parents", "-n", "1", commit, "--"]).ok_or_else(unknown)?;
    let first_parent = String::from_utf8_lossy(&parents)
        .split_whitespace()
        .nth(1)
        .map(str::to_string);
    let names = match first_parent.as_deref() {
        Some(parent) => git_stdout(
            dir,
            &[
                "diff-tree",
                "-r",
                "-z",
                "--name-only",
                "--no-renames",
                "--no-commit-id",
                parent,
                commit,
            ],
        ),
        None => git_stdout(
            dir,
            &[
                "diff-tree",
                "-r",
                "-z",
                "--name-only",
                "--no-renames",
                "--no-commit-id",
                "--root",
                commit,
            ],
        ),
    }
    .ok_or_else(unreadable)?;
    Ok(String::from_utf8_lossy(&names)
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(|path| relative_to_folder(&prefix, path))
        .collect())
}

/// The files inside the folder `dir` that are not as `commit` holds them (R-SCOPE-3): the files that
/// differ between the commit and the folder, and the new files that git does not ignore. The paths
/// are relative to `dir`, with `/` separators, as [`changed_files`] gives them. Files named in
/// `always_allowed` (such as `TODO.md`) are left out; the rest are sorted, without duplicates. A
/// `commit` that starts with `-` is refused as an unknown commit; one that git cannot compare with
/// the folder is refused with `BAD_VALUE`.
pub fn worktree_differences(
    dir: &Path,
    commit: &str,
    always_allowed: &[&str],
) -> Result<Vec<String>> {
    if commit.starts_with('-') {
        return Err(TodoError::new(
            ErrorCode::BadValue,
            format!("unknown git commit '{commit}'"),
        ));
    }
    let uncomparable = || {
        TodoError::new(
            ErrorCode::BadValue,
            format!("could not compare the folder with git commit '{commit}'"),
        )
    };
    let changed = git_stdout(
        Some(dir),
        &[
            "diff",
            "--name-only",
            "--no-renames",
            "-z",
            "--relative",
            commit,
            "--",
        ],
    )
    .ok_or_else(uncomparable)?;
    let new = git_stdout(
        Some(dir),
        &["ls-files", "--others", "--exclude-standard", "-z"],
    )
    .ok_or_else(uncomparable)?;
    let mut paths: Vec<String> = Vec::new();
    for output in [&changed, &new] {
        for path in String::from_utf8_lossy(output).split('\0') {
            if path.is_empty() || always_allowed.iter().any(|name| same_path(path, name)) {
                continue;
            }
            paths.push(path.to_string());
        }
    }
    paths.sort();
    paths.dedup();
    Ok(paths)
}

/// The commits of `commits` that no other of them contains (`git merge-base --independent`), so the
/// folder is compared with the newest ones (R-SCOPE-3). One commit is its own newest. Without git's
/// answer all of them are kept.
fn newest_of(dir: &Path, commits: &[String]) -> Vec<String> {
    if commits.len() < 2 || commits.iter().any(|commit| commit.starts_with('-')) {
        return commits.to_vec();
    }
    let mut args = vec!["merge-base", "--independent"];
    args.extend(commits.iter().map(String::as_str));
    let newest: Vec<String> = git_stdout(Some(dir), &args)
        .map(|out| {
            String::from_utf8_lossy(&out)
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    if newest.is_empty() {
        commits.to_vec()
    } else {
        newest
    }
}

/// The newest later commit that names each of the files, from one `git log` in `folder`: the commits
/// that `HEAD` has and none of `newest` has (R-SCOPE-8). Git lists the newest commit first, so the
/// first commit that names a file is its newest one; the map gives its short hash. Empty when git fails.
fn later_commits_of(folder: &Path, newest: &[String]) -> HashMap<String, String> {
    let mut args: Vec<String> = [
        "-c",
        "core.quotePath=false",
        "log",
        "-m",
        "--first-parent",
        "--no-renames",
        "--relative",
        "--name-only",
        "--format=%x01%h",
        "HEAD",
    ]
    .map(str::to_string)
    .to_vec();
    args.extend(newest.iter().map(|commit| format!("^{commit}")));
    args.push("--".to_string());
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let Some(log) = git_stdout(Some(folder), &refs) else {
        return HashMap::new();
    };
    // A line that starts with the byte 1 is a commit; the other non-empty lines are files it changed.
    let mut named: HashMap<String, String> = HashMap::new();
    let mut commit: Option<String> = None;
    for line in String::from_utf8_lossy(&log).lines() {
        if let Some(hash) = line.strip_prefix('\u{1}') {
            commit = Some(hash.trim().to_string());
        } else if let Some(hash) = commit.as_ref().filter(|_| !line.is_empty()) {
            named
                .entry(line.to_string())
                .or_insert_with(|| hash.clone());
        }
    }
    named
}

/// The files of the folder of `todo_file` that the commits of a task do not hold as they are on disk
/// (R-SCOPE-3). The folder is compared with the newest of `commits`, and a file counts as held when one
/// of those commits holds it. `TODO.md` and the archive file are always allowed. `always_in_scope` is
/// not used here (R-SCOPE-11): a file it covers must still be committed. A file that differs from
/// `HEAD` too has uncommitted changes; any other file names the newest later commit that changed it
/// (R-SCOPE-8). Empty without git ([`CommitScope::NoGit`]) or without commits.
pub fn uncommitted_files(
    todo_file: &Path,
    folder: &Path,
    cfg: &OpsConfig,
    scope: &CommitScope,
    commits: &[String],
) -> Result<Vec<Uncommitted>> {
    if matches!(scope, CommitScope::NoGit | CommitScope::NoCommit) || commits.is_empty() {
        return Ok(Vec::new());
    }
    let todo_name = todo_file_name(todo_file);
    let allowed = [todo_name.as_str(), cfg.archive_file.as_str()];
    let newest = newest_of(folder, commits);
    let mut lists: Vec<Vec<String>> = Vec::new();
    for commit in &newest {
        lists.push(worktree_differences(folder, commit, &allowed)?);
    }
    let Some((first, rest)) = lists.split_first() else {
        return Ok(Vec::new());
    };
    let left: Vec<&String> = first
        .iter()
        .filter(|file| rest.iter().all(|list| list.contains(file)))
        .collect();
    if left.is_empty() {
        return Ok(Vec::new());
    }
    let differs_from_head = worktree_differences(folder, "HEAD", &allowed)?;
    let later = if left.iter().all(|file| differs_from_head.contains(file)) {
        HashMap::new()
    } else {
        later_commits_of(folder, &newest)
    };
    Ok(left
        .into_iter()
        .map(|path| {
            let later_commit = if differs_from_head.contains(path) {
                None
            } else {
                later.get(path).cloned()
            };
            Uncommitted {
                path: path.clone(),
                later_commit,
            }
        })
        .collect())
}

/// Resolves and verifies a commit given to `done` or to an `apply` operation (R-WRITE-4, NFR-5), with
/// `git rev-parse --short` in `dir`: `HEAD` and names become the short hash of their commit, a hash
/// is kept as given, and a commit git does not know is refused. Without git on `PATH` the trimmed
/// input is returned unchecked. Both commands call this, so they write the same value.
pub fn resolve_commit(raw: &str, dir: Option<&Path>) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(TodoError::new(
            ErrorCode::BadValue,
            "--commit value cannot be empty",
        ));
    }

    let mut cmd = Command::new("git");
    if let Some(d) = dir {
        cmd.current_dir(d);
    }
    let spec = format!("{trimmed}^{{commit}}");
    let output = match cmd
        .args(["rev-parse", "--short", "--verify", &spec])
        .output()
    {
        Ok(o) => o,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Ok(trimmed.to_string());
        }
        Err(e) => {
            return Err(TodoError::new(
                ErrorCode::BadValue,
                format!("failed to run git rev-parse for '{trimmed}': {e}"),
            ));
        }
    };

    if !output.status.success() {
        if !in_git_repository(dir) && !trimmed.eq_ignore_ascii_case("HEAD") {
            return Ok(trimmed.to_string());
        }
        return Err(TodoError::new(
            ErrorCode::BadValue,
            format!("unknown git commit '{trimmed}'"),
        ));
    }

    let resolved = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if trimmed.eq_ignore_ascii_case("HEAD") || !is_hex_hash(trimmed) {
        if resolved.is_empty() {
            Ok(trimmed.to_string())
        } else {
            Ok(resolved)
        }
    } else {
        Ok(trimmed.to_string())
    }
}

/// [`resolve_commit`] for each of `raws`, in order (R-SCOPE-8). A name that gives the same commit as an
/// earlier one is left out, so the short and the full hash of one commit give one name.
pub fn resolve_commits(raws: &[String], dir: Option<&Path>) -> Result<Vec<String>> {
    let mut resolved: Vec<String> = Vec::new();
    for raw in raws {
        let name = resolve_commit(raw, dir)?;
        if !resolved.iter().any(|earlier| same_commit(earlier, &name)) {
            resolved.push(name);
        }
    }
    Ok(resolved)
}

/// Whether two names of a commit, as [`resolve_commit`] gives them, name the same commit: both are
/// hashes and one starts with the other. Names that git did not resolve are never the same.
fn same_commit(a: &str, b: &str) -> bool {
    let (a, b) = (a.to_ascii_lowercase(), b.to_ascii_lowercase());
    is_hex_hash(&a) && is_hex_hash(&b) && (a.starts_with(&b) || b.starts_with(&a))
}

fn is_hex_hash(s: &str) -> bool {
    s.len() >= 4 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The task IDs that a commit subject starts with: the text before the first `:`, split at `,`, when
/// every trimmed part is an ID (`T-021: work`, `T-021, T-022: work`). Without a `:`, or when a part is
/// not an ID, the subject belongs to no task (R-SCOPE-7).
fn subject_ids(subject: &str, ids: &IdConfig) -> Vec<TaskId> {
    let Some((head, _)) = subject.split_once(':') else {
        return Vec::new();
    };
    let parsed: Option<Vec<TaskId>> = head
        .split(',')
        .map(|part| ids.parse_heading_id(part.trim()))
        .collect();
    parsed.unwrap_or_default()
}

/// The commit at HEAD and the newest commit of the task, when HEAD belongs to other tasks only
/// (R-SCOPE-7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherCommit {
    pub head: String,
    pub head_subject: String,
    pub own: String,
    pub own_subject: String,
}

/// Looks at the 50 newest commits of HEAD in `dir` (R-SCOPE-7). When the subject of HEAD names
/// other tasks only and a later commit names `task`, returns HEAD and that newest commit of `task`;
/// otherwise, or when git fails, `None`.
pub fn other_tasks_head(dir: Option<&Path>, task: TaskId, ids: &IdConfig) -> Option<OtherCommit> {
    let log = git_stdout(dir, &["log", "-n", "50", "--format=%h%x00%s", "HEAD", "--"])?;
    let text = String::from_utf8_lossy(&log);
    let commits: Vec<(&str, &str)> = text
        .lines()
        .filter_map(|line| line.split_once('\0'))
        .collect();
    let &(head, head_subject) = commits.first()?;
    let head_ids = subject_ids(head_subject, ids);
    if head_ids.is_empty() || head_ids.contains(&task) {
        return None;
    }
    let &(own, own_subject) = commits
        .iter()
        .skip(1)
        .find(|(_, subject)| subject_ids(subject, ids).contains(&task))?;
    Some(OtherCommit {
        head: head.to_string(),
        head_subject: head_subject.to_string(),
        own: own.to_string(),
        own_subject: own_subject.to_string(),
    })
}

/// `path`, a path from the top of the repository with `/` separators, as a path relative to the
/// folder whose position in the repository is `prefix` (`proj/`, or empty at the top itself).
fn relative_to_folder(prefix: &str, path: &str) -> String {
    let folder: Vec<&str> = prefix.split('/').filter(|part| !part.is_empty()).collect();
    let parts: Vec<&str> = path.split('/').collect();
    let common = folder
        .iter()
        .zip(&parts)
        .take_while(|(a, b)| a == b)
        .count();
    let mut out: Vec<&str> = vec![".."; folder.len() - common];
    out.extend_from_slice(&parts[common..]);
    out.join("/")
}

#[cfg(test)]
mod tests {
    use super::{relative_to_folder, subject_ids};
    use crate::doc::{IdConfig, TaskId};

    #[test]
    fn a_subject_names_the_tasks_it_starts_with() {
        let ids = IdConfig::default();
        assert_eq!(subject_ids("T-021: work", &ids), vec![TaskId(21)]);
        assert_eq!(
            subject_ids("T-021, T-022: work", &ids),
            vec![TaskId(21), TaskId(22)]
        );
        assert!(subject_ids("Release 1.2.0: notes", &ids).is_empty());
        assert!(subject_ids("T-021 work", &ids).is_empty());
        assert!(subject_ids("fix T-021: work", &ids).is_empty());
    }

    #[test]
    fn repository_paths_become_paths_of_the_folder_of_todo_md() {
        assert_eq!(relative_to_folder("proj/", "proj/src/a.rs"), "src/a.rs");
        assert_eq!(relative_to_folder("proj/", "other/x.txt"), "../other/x.txt");
        assert_eq!(relative_to_folder("", "other/x.txt"), "other/x.txt");
        assert_eq!(relative_to_folder("a/b/c/", "a/b/x"), "../x");
        assert_eq!(relative_to_folder("a/b/", "a/b/c/d"), "c/d");
    }
}
