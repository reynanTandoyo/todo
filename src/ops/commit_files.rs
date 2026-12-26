//! What `done --commit` asks git (R-SCOPE-2, NFR-5): whether the folder of `TODO.md` is inside a
//! repository, and which files a commit changed. Git runs before the write lock is taken; the answer
//! is checked against the task's `files` under the lock (`ops::scope::check_done_commit`).
//!
//! git is used only when it is on `PATH`. Without it, or outside a repository, the answer is
//! [`CommitScope::NoGit`] and nothing is checked.

use std::io::ErrorKind;
use std::path::Path;
use std::process::Command;

use crate::doc::{IdConfig, TaskId};
use crate::error::{ErrorCode, Result, TodoError};
use crate::ops::scope::{CommitScope, same_path};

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

/// What `done` needs from git before the lock (R-SCOPE-2) for the `commit` it was given: any name git
/// knows, such as a hash or `HEAD`. Without git the answer is [`CommitScope::NoGit`]; without a
/// commit, [`CommitScope::NoCommit`]. Otherwise it lists the files the commit changed, except the
/// files that are always allowed (`always_allowed`, such as `TODO.md` and the archive file).
pub fn commit_scope(
    dir: Option<&Path>,
    commit: Option<&str>,
    always_allowed: &[&str],
) -> Result<CommitScope> {
    if !in_git_repository(dir) {
        return Ok(CommitScope::NoGit);
    }
    let Some(commit) = commit else {
        return Ok(CommitScope::NoCommit);
    };
    let changed = changed_files(dir, commit)?
        .into_iter()
        .filter(|path| !always_allowed.iter().any(|name| same_path(path, name)))
        .collect();
    Ok(CommitScope::Changed {
        commits: vec![commit.to_string()],
        files: changed,
    })
}

/// [`commit_scope`] for the TODO.md at `todo_file`, as `done` and the `done` operations of `apply`
/// ask it (R-SCOPE-2): `TODO.md` itself and the archive file, `archive_file`, are always allowed.
pub fn scope_of_commit(
    todo_file: &Path,
    archive_file: &str,
    commit: Option<&str>,
) -> Result<CommitScope> {
    let folder = todo_file.parent().filter(|p| !p.as_os_str().is_empty());
    let todo_name = todo_file
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    commit_scope(folder, commit, &[todo_name.as_str(), archive_file])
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
