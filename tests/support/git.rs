//! Git repositories for the tests of commits. A test file that needs them declares `mod common;` and
//! `#[path = "support/git.rs"] mod git_support;`.
//!
//! Starting git is what makes these tests slow, so [`init`] and [`first_commit`] start it only once
//! per test program for the same content. They keep the `.git` folder it made in memory and write a
//! copy of it into the folder of each test, so no test shares a repository with another one.
#![allow(dead_code, clippy::expect_used)]

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use tempfile::TempDir;

use crate::common;

/// What a repository was made from: the committed files with their content, and the message. A
/// repository without a commit has neither.
type Key = (Vec<(String, Vec<u8>)>, String);

/// The `.git` folder of a repository: its folders, parents first, and its files with their content.
#[derive(Clone, Default)]
struct GitFolder {
    folders: Vec<PathBuf>,
    files: Vec<(PathBuf, Vec<u8>)>,
}

impl GitFolder {
    /// Reads the `.git` folder of the repository `dir`.
    fn read(dir: &Path) -> Self {
        let mut found = Self::default();
        let mut open = vec![PathBuf::from(".git")];
        while let Some(folder) = open.pop() {
            for entry in fs::read_dir(dir.join(&folder)).expect("read .git") {
                let entry = entry.expect("entry of .git");
                let rel = folder.join(entry.file_name());
                if entry.file_type().expect("type of the entry").is_dir() {
                    open.push(rel);
                } else {
                    let content = fs::read(entry.path()).expect("read a file of .git");
                    found.files.push((rel, content));
                }
            }
            found.folders.push(folder);
        }
        found
    }

    /// Writes the folder into `dir`.
    fn write(&self, dir: &Path) {
        for folder in &self.folders {
            fs::create_dir_all(dir.join(folder)).expect("create a folder of .git");
        }
        for (rel, content) in &self.files {
            fs::write(dir.join(rel), content).expect("write a file of .git");
        }
    }
}

/// Writes the `.git` folder for `key` into `dir`; `make` makes it with git the first time.
fn copy_or_make(dir: &Path, key: Key, make: impl FnOnce(&Path)) {
    static MADE: OnceLock<Mutex<HashMap<Key, GitFolder>>> = OnceLock::new();
    let made = MADE.get_or_init(Mutex::default);
    let known = made.lock().expect("made repositories").get(&key).cloned();
    let folder = known.unwrap_or_else(|| {
        let tmp = TempDir::new().expect("tempdir");
        for (rel, content) in &key.0 {
            let path = tmp.path().join(rel);
            fs::create_dir_all(path.parent().expect("parent folder")).expect("create folder");
            fs::write(path, content).expect("write file");
        }
        make(tmp.path());
        let folder = GitFolder::read(tmp.path());
        made.lock()
            .expect("made repositories")
            .insert(key, folder.clone());
        folder
    });
    folder.write(dir);
}

/// Runs git in `dir` as an invented author, with the developer's configuration out of the way, and
/// returns its trimmed output. A commit starts no automatic clean-up, which no test needs.
pub fn git(dir: &Path, args: &[&str]) -> String {
    let out = common::git_command()
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", dir.join("no-such-gitconfig"))
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args([
            "-c",
            "user.name=Test User",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "-c",
            "maintenance.auto=false",
        ])
        .args(args)
        .output()
        .expect("run git");
    assert!(
        out.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// Writes `text` to `dir/rel`, making the folders it needs.
pub fn write(dir: &Path, rel: &str, text: &str) {
    let path = dir.join(rel);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).expect("create folder");
    }
    fs::write(path, text).expect("write file");
}

/// Stages `paths` and commits them with `message`.
pub fn commit(dir: &Path, paths: &[&str], message: &str) {
    let mut add = vec!["add", "--"];
    add.extend_from_slice(paths);
    git(dir, &add);
    git(dir, &["commit", "-q", "-m", message]);
}

/// Makes `dir` a repository without a commit, as `git init` does.
pub fn init(dir: &Path) {
    copy_or_make(dir, (Vec::new(), String::new()), |repo| {
        git(repo, &["init", "-q"]);
    });
}

/// Makes `dir` a repository whose only commit, `message`, holds the files `paths` as they are now.
pub fn first_commit(dir: &Path, paths: &[&str], message: &str) {
    let files = paths
        .iter()
        .map(|rel| {
            let content = fs::read(dir.join(rel)).expect("read a file to commit");
            ((*rel).to_string(), content)
        })
        .collect();
    copy_or_make(dir, (files, message.to_string()), |repo| {
        git(repo, &["init", "-q"]);
        commit(repo, paths, message);
    });
}
