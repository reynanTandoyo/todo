//! File scopes (`R-SCOPE-1`, `docs/format.md` §19): the files a task may change, whether two tasks
//! overlap, and the claims of other agents that hold files a task needs.
//!
//! A task *holds* its files while it is claimed, or blocked with an owner, and its claim is fresh
//! (`R-CLAIM-4`). `next`, `next --claim` and `claim` keep a task off the files another agent holds;
//! `show --json` and `list` report them as `files_busy`.

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use chrono::{DateTime, Duration, FixedOffset};
use serde_json::json;

use crate::doc::{Document, Status, Task, TaskId, agent_names_equal};
use crate::error::{ErrorCode, Result, TodoError};
use crate::ops::commit_files::Uncommitted;
use crate::ops::config::OpsConfig;

/// How an entry of `files` names what it covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// One file, such as `src/shader.c`. It also covers what lies below it, since it may name a
    /// folder (from v1.8.1).
    Path,
    /// A folder, ending in `/`, and everything below it.
    Folder,
    /// A pattern with `*`; a `**` part matches any number of folders.
    Pattern,
}

/// One entry of a `files` value, normalised for comparison (`docs/format.md` §19).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScopeEntry {
    /// The entry with `/` separators, no `.` parts and no `:<line>` suffix; lower case on Windows.
    text: String,
    kind: Kind,
}

/// Whether a `files` value says that the task has no files (`R-SCOPE-4`): `none`, `-`, `—` or `–`,
/// or `none` followed by a space, `(` or `:` and a remark, such as `none (hand step in the app)`.
/// Case does not matter. `none.rs` and `none, src/a.rs` are file lists.
#[must_use]
pub fn files_mean_none(value: &str) -> bool {
    let text = value.trim().to_lowercase();
    if matches!(text.as_str(), "none" | "-" | "\u{2014}" | "\u{2013}") {
        return true;
    }
    text.strip_prefix("none")
        .is_some_and(|rest| rest.starts_with([' ', '(', ':']))
}

/// The `files` of a task as a scope: `None` when it has no `files` line or the line says `none`
/// (`R-SCOPE-4`), so the task holds no files, takes no lock and needs no commit for them.
#[must_use]
pub fn declared_files(files: Option<&str>) -> Option<&str> {
    files.filter(|value| !files_mean_none(value))
}

/// The entries of a `files` value as written: one per comma-separated item, trimmed, without the
/// empty items. A value that says `none` has no entries (`R-SCOPE-4`).
pub fn raw_entries(value: &str) -> impl Iterator<Item = &str> {
    let none = files_mean_none(value);
    value
        .split(',')
        .map(str::trim)
        .filter(move |item| !none && !item.is_empty())
}

/// The entries of a `files` value, ready for comparison.
#[must_use]
pub fn parse_files(value: &str) -> Vec<ScopeEntry> {
    raw_entries(value).filter_map(ScopeEntry::parse).collect()
}

/// A path as `files` compares it: `/` separators, no `.` or empty parts, lower case on Windows. A
/// trailing `/` (a folder) is kept. `None` when no part is left.
fn normalise(text: &str) -> Option<String> {
    // One buffer, filled in one pass (`files` is parsed for every task of a wave, T-188).
    let folder = text.ends_with(['/', '\\']);
    let mut out = String::with_capacity(text.len() + 1);
    for part in text
        .split(['/', '\\'])
        .filter(|part| !part.is_empty() && *part != ".")
    {
        if !out.is_empty() {
            out.push('/');
        }
        out.push_str(part);
    }
    if out.is_empty() {
        return None;
    }
    if folder {
        out.push('/');
    }
    if cfg!(windows) {
        if out.is_ascii() {
            out.make_ascii_lowercase();
        } else {
            out = out.to_lowercase();
        }
    }
    Some(out)
}

impl ScopeEntry {
    /// Parses one entry as written. `None` when nothing is left once `.` parts are removed.
    #[must_use]
    pub fn parse(raw: &str) -> Option<Self> {
        let mut text = normalise(strip_line_suffix(raw.trim()))?;
        let folder = text.ends_with('/');
        let kind = if text.contains('*') {
            Kind::Pattern
        } else if folder {
            Kind::Folder
        } else {
            Kind::Path
        };
        // A pattern that names folders covers everything below them: `src/*/` is `src/*/**`.
        if kind == Kind::Pattern && folder {
            text.push_str("**");
        }
        Some(Self { text, kind })
    }

    /// A file named by a path, as a changed file is (`R-SCOPE-2`): a `*` in its name is an ordinary
    /// character, and nothing is cut off as a line number.
    fn file(path: &str) -> Option<Self> {
        let text = normalise(path)?.trim_end_matches('/').to_string();
        Some(Self {
            text,
            kind: Kind::Path,
        })
    }

    /// The text before the first `*`, which is the part of a pattern that is fixed.
    fn fixed(&self) -> &str {
        self.text.split('*').next().unwrap_or_default()
    }

    /// Whether the entry names one file, not a folder or a pattern (`R-DETAIL-2`).
    #[must_use]
    pub fn is_single_file(&self) -> bool {
        self.kind == Kind::Path
    }
}

/// Removes a trailing `:<digits>` line number, as `todo scan` writes it (`src/main.rs:42`). The
/// same holds for `read` paths (`docs/format.md` §19).
pub fn strip_line_suffix(text: &str) -> &str {
    match text.rsplit_once(':') {
        Some((head, digits))
            if !head.is_empty()
                && !digits.is_empty()
                && digits.bytes().all(|b| b.is_ascii_digit()) =>
        {
            head
        }
        _ => text,
    }
}

/// Whether two entries overlap (`R-SCOPE-1`): they are equal, one lies under a folder named by the
/// other, or one can match the other. Two patterns overlap unless their fixed parts differ, so an
/// unclear case counts as an overlap. From v1.8.1 an entry without a trailing / also covers what
/// lies below it, since it may name a folder (GitHub issue 14).
#[must_use]
pub fn entries_overlap(a: &ScopeEntry, b: &ScopeEntry) -> bool {
    match (a.kind, b.kind) {
        (Kind::Path, Kind::Path) => {
            a.text == b.text || lies_below(&a.text, &b.text) || lies_below(&b.text, &a.text)
        }
        (Kind::Path, Kind::Folder) => a.text.starts_with(&b.text) || lies_below(&b.text, &a.text),
        (Kind::Folder, Kind::Path) => b.text.starts_with(&a.text) || lies_below(&a.text, &b.text),
        (Kind::Folder, Kind::Folder) => related(&a.text, &b.text),
        (Kind::Path, Kind::Pattern) => {
            glob_matches(&b.text, &a.text) || pattern_reaches_below(&b.text, &a.text)
        }
        (Kind::Pattern, Kind::Path) => {
            glob_matches(&a.text, &b.text) || pattern_reaches_below(&a.text, &b.text)
        }
        (Kind::Folder, Kind::Pattern) => related(&a.text, b.fixed()),
        (Kind::Pattern, Kind::Folder) => related(a.fixed(), &b.text),
        (Kind::Pattern, Kind::Pattern) => related(a.fixed(), b.fixed()),
    }
}

/// Whether two lists of entries overlap: some entry of one overlaps some entry of the other.
#[must_use]
pub fn scopes_overlap(a: &[ScopeEntry], b: &[ScopeEntry]) -> bool {
    a.iter().any(|x| b.iter().any(|y| entries_overlap(x, y)))
}

/// Whether the changed file `path` lies inside the entries of a task's `files` (R-SCOPE-2). `path`
/// is relative to the folder of `TODO.md`, with `/` or `\` separators. A path that leaves that
/// folder (a `..` part) never does, whatever the entries say.
#[must_use]
pub fn path_in_scope(entries: &[ScopeEntry], path: &str) -> bool {
    if path.split(['/', '\\']).any(|part| part == "..") {
        return false;
    }
    match ScopeEntry::file(path) {
        Some(file) => entries.iter().any(|entry| covers(entry, &file)),
        None => false,
    }
}

/// Whether the entry `entry` covers the changed file `file` (R-SCOPE-2): a file never names a
/// folder, so it can lie below an entry but never covers one.
fn covers(entry: &ScopeEntry, file: &ScopeEntry) -> bool {
    match entry.kind {
        Kind::Path => entry.text == file.text || lies_below(&file.text, &entry.text),
        Kind::Folder => file.text.starts_with(&entry.text),
        Kind::Pattern => glob_matches(&entry.text, &file.text),
    }
}

/// Whether the task entry `entry` lies within the shared entry `shared` (R-SCOPE-5): equal, below
/// it, or a path its pattern matches.
fn within_shared(entry: &ScopeEntry, shared: &ScopeEntry) -> bool {
    if entry.text == shared.text {
        return true;
    }
    match shared.kind {
        Kind::Folder => entry.text.starts_with(&shared.text),
        Kind::Path => lies_below(&entry.text, &shared.text),
        Kind::Pattern => entry.kind == Kind::Path && glob_matches(&shared.text, &entry.text),
    }
}

/// `entries` without those that lie within an entry of `shared` (R-SCOPE-5, the shared_files of
/// todo.toml).
#[must_use]
pub fn without_shared(entries: Vec<ScopeEntry>, shared: &[ScopeEntry]) -> Vec<ScopeEntry> {
    if shared.is_empty() {
        return entries;
    }
    entries
        .into_iter()
        .filter(|entry| !shared.iter().any(|s| within_shared(entry, s)))
        .collect()
}

/// Whether two paths name the same file, compared the way `files` entries are (case is ignored on
/// Windows). Used for `TODO.md` and the archive file, which `done --commit` always allows.
#[must_use]
pub fn same_path(a: &str, b: &str) -> bool {
    match (ScopeEntry::file(a), ScopeEntry::file(b)) {
        (Some(x), Some(y)) => x == y,
        _ => false,
    }
}

/// Groups items into lanes (`R-WAVE-1`): items whose file scopes overlap, directly or through other
/// items, share a lane, because they must run one after another. `scopes` holds the parsed `files`
/// of each item, in order. The result gives the lane of each item, numbered from 0 in order of first
/// appearance; an item without files is a lane of its own.
///
/// The result is the one a comparison of every pair of items gives (see [`scopes_overlap`]), found
/// faster: two single files overlap only when they are equal or one lies below the other, so each
/// is looked up by its text, and only folders and patterns are compared with the entries before
/// them. A wave of thousands of tasks with files under one folder therefore costs about one lookup
/// per file (T-182).
#[must_use]
pub fn overlap_lanes(scopes: &[Vec<ScopeEntry>]) -> Vec<usize> {
    let mut parent: Vec<usize> = (0..scopes.len()).collect();
    // The first item that names each single file, by its text.
    let mut first_owner: HashMap<&str, usize> = HashMap::new();
    // Every entry seen so far, with its item, and the folders and patterns among them.
    let mut seen: Vec<(usize, &ScopeEntry)> = Vec::new();
    let mut wide: Vec<(usize, &ScopeEntry)> = Vec::new();
    for (item, list) in scopes.iter().enumerate() {
        for entry in list {
            if entry.is_single_file() {
                match first_owner.entry(entry.text.as_str()) {
                    Entry::Occupied(owner) => union_items(&mut parent, item, *owner.get()),
                    Entry::Vacant(slot) => {
                        slot.insert(item);
                    }
                }
                for &(other, other_entry) in &wide {
                    if entries_overlap(entry, other_entry) {
                        union_items(&mut parent, item, other);
                    }
                }
            } else {
                for &(other, other_entry) in &seen {
                    if entries_overlap(entry, other_entry) {
                        union_items(&mut parent, item, other);
                    }
                }
                wide.push((item, entry));
            }
            seen.push((item, entry));
        }
    }
    // A single file also covers what lies below it (GitHub issue 14): join each single file with the
    // item that names a folder above it without the trailing /. Items that name the same text are
    // already joined, so the first owner stands for all of them.
    for (item, list) in scopes.iter().enumerate() {
        for entry in list.iter().filter(|entry| entry.is_single_file()) {
            for (cut, _) in entry.text.match_indices('/') {
                if let Some(&owner) = first_owner.get(&entry.text[..cut]) {
                    union_items(&mut parent, item, owner);
                }
            }
        }
    }
    // The lane number of each root, given when the root is first met (`usize::MAX` until then).
    let mut lane_of_root: Vec<usize> = vec![usize::MAX; scopes.len()];
    let mut lanes = 0usize;
    (0..scopes.len())
        .map(|item| {
            let root = find_root(&mut parent, item);
            if lane_of_root[root] == usize::MAX {
                lane_of_root[root] = lanes;
                lanes += 1;
            }
            lane_of_root[root]
        })
        .collect()
}

/// Joins the sets of items `a` and `b` (`parent` is the forest of [`find_root`]).
fn union_items(parent: &mut [usize], a: usize, b: usize) {
    let root_a = find_root(parent, a);
    let root_b = find_root(parent, b);
    if root_a != root_b {
        parent[root_a] = root_b;
    }
}

/// The root of `x` in a forest of items, with path halving.
fn find_root(parent: &mut [usize], mut x: usize) -> usize {
    while parent[x] != x {
        parent[x] = parent[parent[x]];
        x = parent[x];
    }
    x
}

/// Whether one of two texts starts with the other.
fn related(x: &str, y: &str) -> bool {
    x.starts_with(y) || y.starts_with(x)
}

/// Whether `path` lies below `folder`: it starts with `folder` and the next character is `/`.
fn lies_below(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// Whether `pattern` matches the whole of `path`: `*` matches any characters except `/`, and a
/// `**` part matches any number of folders (`docs/format.md` §19).
fn glob_matches(pattern: &str, path: &str) -> bool {
    let parts: Vec<&str> = pattern.split('/').collect();
    let names: Vec<&str> = path.split('/').collect();
    segments_match(&parts, &names)
}

fn segments_match(pattern: &[&str], names: &[&str]) -> bool {
    match pattern.split_first() {
        None => names.is_empty(),
        Some((&"**", rest)) => (0..=names.len()).any(|skip| {
            names
                .get(skip..)
                .is_some_and(|tail| segments_match(rest, tail))
        }),
        Some((part, rest)) => match names.split_first() {
            Some((name, names_rest)) => {
                wildcard_matches(part, name) && segments_match(rest, names_rest)
            }
            None => false,
        },
    }
}

/// Whether `pattern` can match a path below `folder`: a path that starts with the whole of `folder`
/// and goes on. An entry without a trailing `/` may name a folder (from v1.8.1).
fn pattern_reaches_below(pattern: &str, folder: &str) -> bool {
    let parts: Vec<&str> = pattern.split('/').collect();
    let names: Vec<&str> = folder.split('/').collect();
    reaches_below(&parts, &names)
}

/// The recursion of [`pattern_reaches_below`]: `pattern` has to match the parts of `names` one by
/// one, and once the folder is used up, any part left of the pattern reaches below it.
fn reaches_below(pattern: &[&str], names: &[&str]) -> bool {
    match (pattern.split_first(), names.split_first()) {
        (Some((&"**", _)), _) => true,
        (None, _) => false,
        (Some(_), None) => true,
        (Some((part, rest)), Some((name, names_rest))) => {
            wildcard_matches(part, name) && reaches_below(rest, names_rest)
        }
    }
}

/// Whether `text` matches `pattern`, where `*` matches any run of characters.
fn wildcard_matches(pattern: &str, text: &str) -> bool {
    let pat: Vec<char> = pattern.chars().collect();
    let txt: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    // The last `*` seen, and the text position it has consumed up to.
    let mut star: Option<(usize, usize)> = None;
    while ti < txt.len() {
        match pat.get(pi) {
            Some(&'*') => {
                star = Some((pi, ti));
                pi += 1;
            }
            Some(&c) if txt.get(ti) == Some(&c) => {
                pi += 1;
                ti += 1;
            }
            _ => match star {
                Some((star_pi, star_ti)) => {
                    pi = star_pi + 1;
                    star = Some((star_pi, star_ti + 1));
                    ti = star_ti + 1;
                }
                None => return false,
            },
        }
    }
    pat.iter().skip(pi).all(|&c| c == '*')
}

/// Why an entry of `files` is not a path inside the folder of `TODO.md`, or `None` when it is.
#[must_use]
pub fn outside_folder_reason(raw: &str) -> Option<&'static str> {
    let stripped = strip_line_suffix(raw.trim());
    if stripped.starts_with(['/', '\\'])
        || matches!(stripped.as_bytes(), [d, b':', ..] if d.is_ascii_alphabetic())
    {
        return Some("is absolute");
    }
    if stripped.split(['/', '\\']).any(|part| part == "..") {
        return Some("leaves the folder of TODO.md");
    }
    None
}

/// Whether `task` holds its files (`R-SCOPE-1`): it is claimed with a fresh claim, or it is blocked
/// with an owner and a fresh claim. A task that is open, done or dropped holds nothing.
#[must_use]
pub fn holds_files(task: &Task, now: DateTime<FixedOffset>, cfg: &OpsConfig) -> bool {
    match task.status {
        Status::Claimed => !cfg.is_claim_stale(task, now),
        Status::Blocked => task.owner.is_some() && claim_within_ttl(task, now, cfg),
        Status::Open | Status::Done | Status::Dropped => false,
    }
}

/// Whether the claim of `task` is no older than `claim_ttl_hours` (`R-CLAIM-4`). A claim without a
/// valid timestamp is not fresh.
fn claim_within_ttl(task: &Task, now: DateTime<FixedOffset>, cfg: &OpsConfig) -> bool {
    let ttl_secs = i64::try_from(cfg.claim_ttl_hours)
        .unwrap_or(i64::MAX / 3600)
        .saturating_mul(3600);
    cfg.claim_age(task, now)
        .is_some_and(|age| age <= Duration::seconds(ttl_secs))
}

/// The tasks other than `except` that hold files overlapping `entries` (R-SCOPE-1), in file order,
/// leaving out the tasks `agent` holds and, in each holder's files, the entries within `shared`.
#[must_use]
pub fn holders_of<'a>(
    doc: &'a Document,
    entries: &[ScopeEntry],
    except: TaskId,
    agent: Option<&str>,
    now: DateTime<FixedOffset>,
    cfg: &OpsConfig,
    shared: &[ScopeEntry],
) -> Vec<&'a Task> {
    doc.tasks
        .iter()
        .filter(|other| {
            other.id != except
                && holds_files(other, now, cfg)
                && !agent.is_some_and(|a| {
                    other
                        .owner
                        .as_deref()
                        .is_some_and(|owner| agent_names_equal(owner, a))
                })
                && other.files.as_deref().is_some_and(|theirs| {
                    scopes_overlap(entries, &without_shared(parse_files(theirs), shared))
                })
        })
        .collect()
}

/// The tasks that hold files `task` names (`R-SCOPE-1`), in file order. `task` itself is not one of
/// them, and neither are the tasks that `agent` holds: `agent` is the one asking (`next`, `claim`),
/// or the owner of `task` for `show` and `list`. `None` counts every holder as another agent.
/// Entries within shared_files (R-SCOPE-5) never count.
#[must_use]
pub fn files_busy<'a>(
    doc: &'a Document,
    task: &Task,
    agent: Option<&str>,
    now: DateTime<FixedOffset>,
    cfg: &OpsConfig,
) -> Vec<&'a Task> {
    let Some(files) = declared_files(task.files.as_deref()) else {
        return Vec::new();
    };
    let mine = without_shared(parse_files(files), &cfg.shared_files);
    if mine.is_empty() {
        return Vec::new();
    }
    holders_of(doc, &mine, task.id, agent, now, cfg, &cfg.shared_files)
}

/// The tasks in the way as a refusal names them: `T-002 (claimed by bob), T-005 (blocked, ...)`.
#[must_use]
pub fn holders_text(busy: &[&Task], cfg: &OpsConfig) -> String {
    let ids: Vec<String> = busy.iter().map(|t| cfg.id_config.format_id(t.id)).collect();
    let in_the_way: Vec<String> = busy
        .iter()
        .zip(&ids)
        .map(|(t, id)| format!("{id} ({})", holder_text(t, id)))
        .collect();
    in_the_way.join(", ")
}

/// The `FILES_BUSY` refusal (`R-CLAIM-2`) for the claim of `task_id`, naming the tasks in the way.
#[must_use]
pub fn files_busy_error(task_id: &str, busy: &[&Task], cfg: &OpsConfig) -> TodoError {
    let ids: Vec<String> = busy.iter().map(|t| cfg.id_config.format_id(t.id)).collect();
    TodoError::new(
        ErrorCode::FilesBusy,
        format!(
            "task {task_id} shares files with {}; pass --force to claim it anyway",
            holders_text(busy, cfg)
        ),
    )
    .with_task(task_id)
    .with_detail("files_busy", json!(ids))
}

/// How a holder is described in a refusal: its status and owner. A blocked holder also names the
/// command that frees its files (issue 11), since releasing it is what gives them back.
fn holder_text(task: &Task, id: &str) -> String {
    let owner = task.owner.as_deref().unwrap_or("nobody");
    match task.status {
        Status::Blocked => format!(
            "blocked, owned by {owner}; if nobody works on it, todo release {id} --force frees its files"
        ),
        _ => format!("claimed by {owner}"),
    }
}

/// Checks the file scope of a claim of `task` by `agent` (`R-CLAIM-2`, `R-SCOPE-1`).
///
/// The claim is refused with `FILES_BUSY` when another agent holds a file the task names, unless
/// `force` is given. With `force` the result is the note that records the override
/// (`docs/format.md` §9). Refreshing one's own live claim takes no new files, so it is not checked.
pub fn check_claim_files(
    doc: &Document,
    task: &Task,
    agent: &str,
    force: bool,
    now: DateTime<FixedOffset>,
    cfg: &OpsConfig,
) -> Result<Option<String>> {
    let own_live_claim = task.status == Status::Claimed
        && task
            .owner
            .as_deref()
            .is_some_and(|owner| agent_names_equal(owner, agent))
        && !cfg.is_claim_stale(task, now);
    if own_live_claim {
        return Ok(None);
    }
    let busy = files_busy(doc, task, Some(agent), now, cfg);
    if busy.is_empty() {
        // Holders that overlap only through shared_files do not refuse the claim, but the note says
        // who they are, so the orchestrator can expect the merge (R-SCOPE-5).
        let Some(files) =
            declared_files(task.files.as_deref()).filter(|_| !cfg.shared_files.is_empty())
        else {
            return Ok(None);
        };
        let raw = parse_files(files);
        let beside = holders_of(doc, &raw, task.id, Some(agent), now, cfg, &[]);
        if beside.is_empty() {
            return Ok(None);
        }
        let ids: Vec<String> = beside
            .iter()
            .map(|t| cfg.id_config.format_id(t.id))
            .collect();
        return Ok(Some(format!(
            "claimed beside {} (shared files)",
            ids.join(", ")
        )));
    }
    if force {
        let ids: Vec<String> = busy.iter().map(|t| cfg.id_config.format_id(t.id)).collect();
        return Ok(Some(format!(
            "forced claim (files held by {})",
            ids.join(", ")
        )));
    }
    Err(files_busy_error(
        &cfg.id_config.format_id(task.id),
        &busy,
        cfg,
    ))
}

/// What `done` learnt from git before the write lock is taken, for the `--commit` it was given
/// (R-SCOPE-2, NFR-5). [`check_done_commit`] checks it against the task's `files` under the lock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CommitScope {
    /// No git repository holds `TODO.md`, or git is not on `PATH`: nothing is checked, and
    /// `--commit` stays optional, as before v0.8.
    NoGit,
    /// Git can be used, and `done` got no `--commit`.
    NoCommit,
    /// Git can be used, and `done` got a commit.
    Changed {
        /// The commits as they were given to git, such as `08ca7bd` or `HEAD`.
        commits: Vec<String>,
        /// The files the commits changed, relative to the folder of `TODO.md`, with `/` separators and
        /// without `TODO.md` and the archive file. A path outside that folder starts with `../`.
        files: Vec<String>,
    },
}

/// Up to this many files are named in a refusal or a note (R-SCOPE-10).
const FILES_NAMED: usize = 5;

/// Up to this many folders are counted by name in a refusal or a note; the files of the others are
/// one last part (R-SCOPE-10).
const FOLDERS_NAMED: usize = 5;

/// The files of a refusal or a `--force` note, as R-SCOPE-10 writes them. Up to `FILES_NAMED` files
/// are named, joined with `, `. More become a count, the commits (when given) and a count by top
/// folder, the largest first: `61 files in 08ca7bd (crates/ 38, src/ 15, ./ 8)`. `./` stands for a
/// file next to `TODO.md`.
#[must_use]
pub fn files_text(files: &[&str], commits: &[String]) -> String {
    if files.len() <= FILES_NAMED {
        return files.join(", ");
    }
    let mut counts: HashMap<&str, usize> = HashMap::new();
    for &file in files {
        let folder = match file.find('/') {
            Some(cut) => &file[..=cut],
            None => "./",
        };
        *counts.entry(folder).or_insert(0) += 1;
    }
    let mut folders: Vec<(&str, usize)> = counts.into_iter().collect();
    folders.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
    let rest: usize = folders
        .iter()
        .skip(FOLDERS_NAMED)
        .map(|(_, count)| count)
        .sum();
    let mut parts: Vec<String> = folders
        .iter()
        .take(FOLDERS_NAMED)
        .map(|(name, count)| format!("{name} {count}"))
        .collect();
    if rest > 0 {
        parts.push(format!("{rest} in other folders"));
    }
    let counted = parts.join(", ");
    if commits.is_empty() {
        format!("{} files ({counted})", files.len())
    } else {
        format!(
            "{} files in {} ({counted})",
            files.len(),
            commits.join(", ")
        )
    }
}

/// Checks a `done` of `task` against its `files` and the commit it named (`R-SCOPE-2`). A task
/// without `files` is not checked. A commit that changed a file outside `files` is refused
/// (`OUT_OF_SCOPE`) unless `force` is given; then the returned note records the files. A task at
/// or below the target level that has `files` needs its commit while git is there (`MISSING_FIELD`);
/// `force` does not override that.
pub fn check_done_commit(
    task: &Task,
    cfg: &OpsConfig,
    scope: &CommitScope,
    force: bool,
    id_str: &str,
) -> Result<Option<String>> {
    let Some(files) = declared_files(task.files.as_deref()) else {
        return Ok(None);
    };
    match scope {
        CommitScope::NoGit => Ok(None),
        CommitScope::NoCommit if cfg.is_at_or_below_target(task.difficulty.as_deref()) => Err(TodoError::new(
            ErrorCode::MissingField,
            format!(
                "{id_str} names files, so done needs the commit that holds its work: pass --commit HEAD"
            ),
        )
        .with_task(id_str)),
        CommitScope::NoCommit => Ok(None),
        CommitScope::Changed {
            commits,
            files: changed,
        } => {
            let entries = parse_files(files);
            let outside: Vec<&str> = changed
                .iter()
                .map(String::as_str)
                .filter(|path| !path_in_scope(&entries, path))
                .collect();
            if outside.is_empty() {
                return Ok(None);
            }
            let list = files_text(&outside, commits);
            if force {
                return Ok(Some(format!("forced done outside files: {list}")));
            }
            Err(TodoError::new(
                ErrorCode::OutOfScope,
                format!(
                    "{id_str} changed files outside its files: {list}; add them with todo set {id_str} --add-files <files> --note <why>, name every task this commit finishes in one done, or pass --force to finish it anyway"
                ),
            )
            .with_task(id_str)
            .with_detail("files_outside", json!(outside)))
        }
    }
}

/// Checks a `done` that finishes several tasks with one commit (`R-SCOPE-9`), and returns the scope
/// to check each of them with afterwards, in [`check_done_commit`]. `tasks` pairs each task with its
/// ID, which is the text of the pair. The files of the commits are compared with the `files` of all
/// the tasks together: a file that one of them covers is left out, and each task keeps its own
/// `files`.
///
/// `NoGit` means that nothing is left to check: `scope` names no commit, a task has no `files` line,
/// no task declares files (`declared_files`), or every changed file lies inside them. Without
/// `force` a file outside all the tasks refuses the command (`OUT_OF_SCOPE`), naming the first ID.
/// With `force` the result is `Changed` with the same commits and only those files, so that
/// `check_done_commit` writes the usual note on each task.
pub fn check_shared_commit(
    tasks: &[(&Task, String)],
    scope: &CommitScope,
    force: bool,
) -> Result<CommitScope> {
    let CommitScope::Changed {
        commits,
        files: changed,
    } = scope
    else {
        return Ok(CommitScope::NoGit);
    };
    // A task without a `files` line is not checked, so the comparison is left out (R-SCOPE-2).
    if tasks.iter().any(|(task, _)| task.files.is_none()) {
        return Ok(CommitScope::NoGit);
    }
    let declared: Vec<&str> = tasks
        .iter()
        .filter_map(|(task, _)| declared_files(task.files.as_deref()))
        .collect();
    if declared.is_empty() {
        return Ok(CommitScope::NoGit);
    }
    let entries: Vec<ScopeEntry> = declared.iter().copied().flat_map(parse_files).collect();
    let outside: Vec<&str> = changed
        .iter()
        .map(String::as_str)
        .filter(|path| !path_in_scope(&entries, path))
        .collect();
    if outside.is_empty() {
        return Ok(CommitScope::NoGit);
    }
    if force {
        return Ok(CommitScope::Changed {
            commits: commits.clone(),
            files: outside.iter().map(|&path| path.to_string()).collect(),
        });
    }
    let ids: Vec<&str> = tasks.iter().map(|(_, id)| id.as_str()).collect();
    let first = ids.first().copied().unwrap_or_default();
    let list = files_text(&outside, commits);
    Err(TodoError::new(
        ErrorCode::OutOfScope,
        format!(
            "{} changed files outside the files of these tasks: {list}; add them with todo set {first} --add-files <files> --note <why>, or pass --force to finish them anyway",
            ids.join(", ")
        ),
    )
    .with_task(first)
    .with_detail("files_outside", json!(outside)))
}

/// Checks that the commits `done --commit` names hold the task's files as they are on disk
/// (`R-SCOPE-3`). `differences` are the files that the commits do not hold, in the folder where
/// the `verify` command runs, relative to the folder of `TODO.md` with `/` separators; the caller
/// leaves out `TODO.md` and the archive file, which never count. The ones inside the task's `files`
/// are checked: a file with uncommitted changes (`later_commit` is `None`) refuses `done` with the
/// first part of the message; a file that a later commit changed (R-SCOPE-8) refuses it with the
/// second part, which names that commit. Both come with `UNCOMMITTED_CHANGES`. A task without
/// `files` is not checked. With `force` the returned note records both kinds.
pub fn check_done_committed(
    task: &Task,
    differences: &[Uncommitted],
    force: bool,
    id_str: &str,
) -> Result<Option<String>> {
    let Some(files) = declared_files(task.files.as_deref()) else {
        return Ok(None);
    };
    let entries = parse_files(files);
    let kept: Vec<&Uncommitted> = differences
        .iter()
        .filter(|file| path_in_scope(&entries, &file.path))
        .collect();
    if kept.is_empty() {
        return Ok(None);
    }
    let uncommitted: Vec<&str> = kept
        .iter()
        .filter(|file| file.later_commit.is_none())
        .map(|file| file.path.as_str())
        .collect();
    let later: Vec<(&str, &str)> = kept
        .iter()
        .filter_map(|file| {
            file.later_commit
                .as_deref()
                .map(|commit| (file.path.as_str(), commit))
        })
        .collect();
    let later_texts: Vec<String> = later
        .iter()
        .map(|(path, commit)| format!("{path} ({commit})"))
        .collect();
    let later_refs: Vec<&str> = later_texts.iter().map(String::as_str).collect();

    let mut parts: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    if !uncommitted.is_empty() {
        let list = files_text(&uncommitted, &[]);
        parts.push(format!(
            "{id_str} has changes in its files that the commit does not hold: {list}; commit them and run done again with --commit HEAD, or pass --force to finish it anyway"
        ));
        notes.push(format!("forced done with uncommitted changes: {list}"));
    }
    if !later_refs.is_empty() {
        let list = files_text(&later_refs, &[]);
        parts.push(format!(
            "{id_str} has files that a later commit changed: {list}; if that commit belongs to {id_str}, name it too with a second --commit, or pass --force to finish it anyway"
        ));
        notes.push(format!(
            "forced done with files changed in later commits: {list}"
        ));
    }
    if force {
        return Ok(Some(notes.join("; ")));
    }
    let paths: Vec<&str> = kept.iter().map(|file| file.path.as_str()).collect();
    let mut err = TodoError::new(ErrorCode::UncommittedChanges, parts.join(". "))
        .with_task(id_str)
        .with_detail("files_uncommitted", json!(paths));
    if !later.is_empty() {
        let pairs: Vec<serde_json::Value> = later
            .iter()
            .map(|(file, commit)| json!({"file": file, "commit": commit}))
            .collect();
        err = err.with_detail("later_commits", json!(pairs));
    }
    Err(err)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An invented document with one task; `files` is its `files` value, or no `files` line.
    fn document(files: Option<&str>) -> Document {
        let files_line = files
            .map(|value| format!("- files: {value}\n"))
            .unwrap_or_default();
        let text = format!(
            "<!-- TEST FIXTURE: invented data, not a real task list -->\n\
### T-001 · Title\n\
- status: open\n\
- priority: P1 · difficulty: 2\n\
{files_line}"
        );
        Document::parse_bytes_with_config(text.as_bytes(), crate::doc::IdConfig::default()).unwrap()
    }

    /// The files of `paths` as uncommitted changes: no later commit changed them.
    fn differences(paths: &[&str]) -> Vec<Uncommitted> {
        paths
            .iter()
            .map(|path| Uncommitted {
                path: (*path).to_string(),
                later_commit: None,
            })
            .collect()
    }

    /// The names of `paths`, as `CommitScope::Changed` holds the files a commit changed.
    fn names(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|path| (*path).to_string()).collect()
    }

    #[test]
    fn a_difference_inside_files_refuses_done_and_names_only_that_file() {
        let doc = document(Some("src/"));
        let err = check_done_committed(
            &doc.tasks[0],
            &differences(&["src/a.rs", "other.txt"]),
            false,
            "T-001",
        )
        .unwrap_err();
        assert_eq!(err.code, ErrorCode::UncommittedChanges);
        assert!(err.message.contains("src/a.rs"), "{}", err.message);
        assert!(!err.message.contains("other.txt"), "{}", err.message);
        assert_eq!(
            err.details.extra.get("files_uncommitted"),
            Some(&json!(["src/a.rs"]))
        );
    }

    #[test]
    fn force_finishes_done_and_the_note_names_the_file() {
        let doc = document(Some("src/"));
        let note = check_done_committed(
            &doc.tasks[0],
            &differences(&["src/a.rs", "other.txt"]),
            true,
            "T-001",
        )
        .unwrap();
        assert_eq!(
            note.as_deref(),
            Some("forced done with uncommitted changes: src/a.rs")
        );
    }

    #[test]
    fn a_file_with_uncommitted_changes_and_one_a_later_commit_changed_give_both_parts() {
        let doc = document(Some("src/"));
        let items = vec![
            Uncommitted {
                path: "src/a.rs".to_string(),
                later_commit: None,
            },
            Uncommitted {
                path: "src/b.rs".to_string(),
                later_commit: Some("9cc2ad2".to_string()),
            },
        ];
        let err = check_done_committed(&doc.tasks[0], &items, false, "T-001").unwrap_err();
        assert_eq!(err.code, ErrorCode::UncommittedChanges);
        assert_eq!(
            err.message,
            "T-001 has changes in its files that the commit does not hold: src/a.rs; commit them and run done again with --commit HEAD, or pass --force to finish it anyway. T-001 has files that a later commit changed: src/b.rs (9cc2ad2); if that commit belongs to T-001, name it too with a second --commit, or pass --force to finish it anyway"
        );
        assert_eq!(
            err.details.extra.get("files_uncommitted"),
            Some(&json!(["src/a.rs", "src/b.rs"]))
        );
        assert_eq!(
            err.details.extra.get("later_commits"),
            Some(&json!([{"file": "src/b.rs", "commit": "9cc2ad2"}]))
        );
        let note = check_done_committed(&doc.tasks[0], &items, true, "T-001").unwrap();
        assert_eq!(
            note.as_deref(),
            Some(
                "forced done with uncommitted changes: src/a.rs; forced done with files changed in later commits: src/b.rs (9cc2ad2)"
            )
        );
    }

    #[test]
    fn a_task_without_files_is_not_checked() {
        let doc = document(None);
        let result =
            check_done_committed(&doc.tasks[0], &differences(&["src/a.rs"]), false, "T-001");
        assert_eq!(result.unwrap(), None);
    }

    #[test]
    fn no_differences_pass() {
        let doc = document(Some("src/"));
        let result = check_done_committed(&doc.tasks[0], &[], false, "T-001");
        assert_eq!(result.unwrap(), None);
    }

    #[test]
    fn differences_outside_files_pass() {
        let doc = document(Some("src/"));
        let result =
            check_done_committed(&doc.tasks[0], &differences(&["other.txt"]), false, "T-001");
        assert_eq!(result.unwrap(), None);
    }

    #[test]
    fn a_pattern_covers_its_folder_only() {
        let doc = document(Some("src/*.rs"));
        let refused =
            check_done_committed(&doc.tasks[0], &differences(&["src/a.rs"]), false, "T-001");
        assert_eq!(refused.unwrap_err().code, ErrorCode::UncommittedChanges);
        let passed = check_done_committed(
            &doc.tasks[0],
            &differences(&["src/sub/a.rs"]),
            false,
            "T-001",
        );
        assert_eq!(passed.unwrap(), None);
    }

    #[test]
    fn a_files_value_that_says_none_means_no_files() {
        for value in [
            "none",
            "None",
            " NONE ",
            "-",
            "\u{2014}",
            "\u{2013}",
            "none (hand step in the installed app)",
            "none: hand step",
            "none for now",
        ] {
            assert!(files_mean_none(value), "{value}");
            assert_eq!(raw_entries(value).count(), 0, "{value}");
            assert!(parse_files(value).is_empty(), "{value}");
            assert_eq!(declared_files(Some(value)), None, "{value}");
        }
        for value in [
            "none.rs",
            "none, src/a.rs",
            "src/none",
            "nonexistent/",
            "src/a.rs",
        ] {
            assert!(!files_mean_none(value), "{value}");
            assert_eq!(declared_files(Some(value)), Some(value), "{value}");
        }
        assert_eq!(declared_files(None), None);
    }

    fn texts(entries: &[ScopeEntry]) -> Vec<&str> {
        entries.iter().map(|entry| entry.text.as_str()).collect()
    }

    #[test]
    fn without_shared_keeps_everything_with_an_empty_list() {
        let entries = parse_files("src/lib.rs, frame/messages/, gen/*.ts");
        assert_eq!(without_shared(entries.clone(), &[]), entries);
    }

    #[test]
    fn without_shared_drops_the_entries_within_a_shared_entry() {
        let shared = parse_files("src/lib.rs, frame/messages/, gen/*.ts");
        let entries = parse_files(
            "src/lib.rs, frame/messages/de.ftl, frame/messages/, gen/a.ts, src/main.rs, src/, frame/",
        );
        let kept = without_shared(entries, &shared);
        assert_eq!(texts(&kept), ["src/main.rs", "src/", "frame/"]);
    }

    #[test]
    fn a_shared_entry_without_a_slash_covers_what_lies_below_it() {
        let shared = parse_files("frame/messages");
        let entries = parse_files("frame/messages/de.ftl");
        assert!(without_shared(entries, &shared).is_empty());
    }

    #[test]
    fn five_files_are_all_named_whatever_the_commit() {
        let files = [
            "src/a.rs",
            "src/b.rs",
            "tests/c.rs",
            "README.md",
            "docs/d.md",
        ];
        assert_eq!(
            files_text(&files, &[]),
            "src/a.rs, src/b.rs, tests/c.rs, README.md, docs/d.md"
        );
        assert_eq!(
            files_text(&files, &["08ca7bd".to_string()]),
            "src/a.rs, src/b.rs, tests/c.rs, README.md, docs/d.md"
        );
    }

    #[test]
    fn six_files_in_one_folder_are_counted_with_their_commit() {
        let files = [
            "src/a.rs", "src/b.rs", "src/c.rs", "src/d.rs", "src/e.rs", "src/f.rs",
        ];
        assert_eq!(
            files_text(&files, &["08ca7bd".to_string()]),
            "6 files in 08ca7bd (src/ 6)"
        );
    }

    #[test]
    fn a_list_over_seven_folders_is_sorted_and_ends_in_the_other_folders() {
        // Eight folders, `./` for the two files next to TODO.md; `docs/`, `examples/` and `lib/` are
        // the three folders left out.
        let files = [
            "src/a.rs",
            "src/b.rs",
            "src/c.rs",
            "crates/x.rs",
            "crates/y.rs",
            "tests/t1.rs",
            "tests/t2.rs",
            "README.md",
            "NOTES.md",
            "docs/d.md",
            "lib/l.rs",
            "bin/b.rs",
            "examples/e.rs",
        ];
        assert_eq!(
            files_text(&files, &["08ca7bd".to_string()]),
            "13 files in 08ca7bd (src/ 3, ./ 2, crates/ 2, tests/ 2, bin/ 1, 3 in other folders)"
        );
    }

    #[test]
    fn two_commits_are_both_named() {
        let files = [
            "src/a.rs", "src/b.rs", "src/c.rs", "src/d.rs", "src/e.rs", "src/f.rs",
        ];
        let commits = ["08ca7bd".to_string(), "1a2b3c4".to_string()];
        assert_eq!(
            files_text(&files, &commits),
            "6 files in 08ca7bd, 1a2b3c4 (src/ 6)"
        );
    }

    #[test]
    fn without_commits_there_is_no_in() {
        let files = [
            "src/a.rs", "src/b.rs", "src/c.rs", "src/d.rs", "src/e.rs", "src/f.rs",
        ];
        let text = files_text(&files, &[]);
        assert_eq!(text, "6 files (src/ 6)");
        assert!(!text.contains(" in "), "{text}");
    }

    /// An invented document with two tasks, T-001 and T-002, each with the `files` value given, or no
    /// `files` line when it is `None`.
    fn two_tasks(first: Option<&str>, second: Option<&str>) -> Document {
        let files_line = |files: Option<&str>| {
            files
                .map(|value| format!("- files: {value}\n"))
                .unwrap_or_default()
        };
        let text = format!(
            "<!-- TEST FIXTURE: invented data, not a real task list -->\n\
### T-001 · Title\n\
- status: open\n\
- priority: P1 · difficulty: 2\n\
{}\
### T-002 · Title\n\
- status: open\n\
- priority: P1 · difficulty: 2\n\
{}",
            files_line(first),
            files_line(second)
        );
        Document::parse_bytes_with_config(text.as_bytes(), crate::doc::IdConfig::default()).unwrap()
    }

    /// The two tasks of [`two_tasks`], each paired with its ID.
    fn pairs(doc: &Document) -> Vec<(&Task, String)> {
        vec![
            (&doc.tasks[0], "T-001".to_string()),
            (&doc.tasks[1], "T-002".to_string()),
        ]
    }

    /// A commit `abc1234` that changed the given files.
    fn commit_of(paths: &[&str]) -> CommitScope {
        CommitScope::Changed {
            commits: vec!["abc1234".to_string()],
            files: names(paths),
        }
    }

    #[test]
    fn tasks_sharing_a_commit_with_their_own_files_give_no_git() {
        let doc = two_tasks(Some("src/a.rs"), Some("src/b.rs"));
        let scope = check_shared_commit(&pairs(&doc), &commit_of(&["src/a.rs", "src/b.rs"]), false)
            .unwrap();
        assert_eq!(scope, CommitScope::NoGit);
    }

    #[test]
    fn a_third_file_outside_all_the_tasks_is_refused_and_named() {
        let doc = two_tasks(Some("src/a.rs"), Some("src/b.rs"));
        let err = check_shared_commit(
            &pairs(&doc),
            &commit_of(&["src/a.rs", "src/b.rs", "src/c.rs"]),
            false,
        )
        .unwrap_err();
        assert_eq!(err.code, ErrorCode::OutOfScope);
        assert!(
            err.message.starts_with(
                "T-001, T-002 changed files outside the files of these tasks: src/c.rs;"
            ),
            "{}",
            err.message
        );
        assert!(!err.message.contains("src/a.rs"), "{}", err.message);
        assert_eq!(err.details.task.as_deref(), Some("T-001"));
        assert_eq!(
            err.details.extra.get("files_outside"),
            Some(&json!(["src/c.rs"]))
        );
    }

    #[test]
    fn with_force_the_result_holds_only_the_file_outside_all_the_tasks() {
        let doc = two_tasks(Some("src/a.rs"), Some("src/b.rs"));
        let scope = check_shared_commit(
            &pairs(&doc),
            &commit_of(&["src/a.rs", "src/b.rs", "src/c.rs"]),
            true,
        )
        .unwrap();
        assert_eq!(
            scope,
            CommitScope::Changed {
                commits: vec!["abc1234".to_string()],
                files: names(&["src/c.rs"]),
            }
        );
    }

    #[test]
    fn a_task_without_a_files_line_leaves_the_comparison_out() {
        let doc = two_tasks(Some("src/a.rs"), None);
        let scope = check_shared_commit(&pairs(&doc), &commit_of(&["src/a.rs", "src/c.rs"]), false)
            .unwrap();
        assert_eq!(scope, CommitScope::NoGit);
    }

    #[test]
    fn a_task_with_files_none_still_refuses_a_file_of_the_other_task() {
        let doc = two_tasks(Some("src/a.rs"), Some("none"));
        let err = check_shared_commit(&pairs(&doc), &commit_of(&["src/a.rs", "src/b.rs"]), false)
            .unwrap_err();
        assert_eq!(err.code, ErrorCode::OutOfScope);
        assert!(err.message.contains("src/b.rs"), "{}", err.message);
        assert_eq!(
            err.details.extra.get("files_outside"),
            Some(&json!(["src/b.rs"]))
        );
    }
}
