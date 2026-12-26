//! `todo set` command: edit task fields and title in place (T-027; R-WRITE-8, R-CLAIM-3).

use std::path::Path;

use clap::Args as ClapArgs;
use serde_json::json;

use crate::atomic::read_file_with_snapshot;
use crate::cli::{
    CommandKind, CommandMeta, Context, edit_one_task, report_task_ok, resolve_opt_text_arg,
    resolve_text_arg,
};
use crate::doc::Status;
use crate::error::{ErrorCode, Result, TodoError};
use crate::lock::current_time;
use crate::ops::commit_files::{resolve_commits, scope_of_commits};
use crate::ops::scope::{
    ScopeEntry, check_done_commit, declared_files, holders_of, holders_text, outside_folder_reason,
    parse_files, raw_entries, strip_line_suffix, without_shared,
};
use crate::ops::verify_lint::verify_line_warnings;
use crate::ops::{
    OpsConfig, SetChange, TaskJson, TaskOp, file_label, parse_doc_for_write, resolve_task_in_doc,
};
use crate::output::Output;

/// Metadata for the `set` command.
pub const META: CommandMeta = CommandMeta {
    name: "set",
    summary: "Edit fields or title of a task",
    kind: CommandKind::Write,
    details: "Updates task fields (`--title`, `--priority`, `--difficulty`, `--type`, `--area`, `--milestone`, `--goal`, `--why`, `--summary`, `--final`, `--depends`, `--files`, `--read`, `--problem`, `--fix`, `--steps`, `--accept`, `--verify`, `--commit`), arbitrary `--field key=value` pairs, or removes fields with `--unset key`. `--steps` takes one step per line and replaces the whole list. `--final <reason>` keeps a task above the target level on purpose; it is refused for a task at the target level, a milestone, question or idea, and `--unset final` removes it. `--milestone` moves the entry, with everything below it, under another milestone; `--unset milestone` makes it top-level. `--commit <hash|HEAD>` replaces the `commit` of a done task after checking, as `done --commit` does, that the commit exists and changed nothing outside the task's `files` (`--force` allows it). Several commits are given with `--commit` again or separated by commas (R-SCOPE-8). Edits combined `- priority:` lines in place. `--add-files <entries> --note <why>` adds entries to files, keeps the ones there and writes the note `files added: <entries> — <why>`; an entry that another agent's task holds refuses it with FILES_BUSY unless --force (R-SCOPE-6). When every entry is listed already, files stays as it is and the note is `files already listed: <entries> — <why>`. For example `todo set T-012 --add-files src/lib.rs --note \"registers the new command\" --agent agent-1`. Refuses changing or unsetting `status`, `owner`, or `claimed`.",
    examples: &[
        "todo set T-012 --priority P0 --area cli --agent agent-1",
        "todo set T-012 --verify \"cargo test\" --steps @steps.txt --agent agent-1",
        "todo set T-012 --final \"the design of the renderer is still open\" --agent planner",
        "todo set T-012 --milestone T-010 --agent agent-1",
        "todo set T-012 --field reqs=R-WRITE-8 --unset fix --agent agent-1",
        "todo set T-012 --title \"New title\" --agent coordinator --force",
    ],
};

/// Arguments for `todo set`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// Task ID (e.g. `T-012`, `t12`, or `12`).
    #[arg(value_name = "TASK")]
    pub task: String,

    /// New task title.
    #[arg(long, value_name = "TEXT")]
    pub title: Option<String>,

    /// New priority (e.g. `P0`, `P1`).
    #[arg(long, value_name = "VALUE")]
    pub priority: Option<String>,

    /// New difficulty: one of the configured `difficulties` (the levels `1` to `5`; `todo help set`).
    #[arg(long, value_name = "VALUE")]
    pub difficulty: Option<String>,

    /// New task type (e.g. `feature`, `bug`).
    #[arg(long = "type", value_name = "VALUE")]
    pub task_type: Option<String>,

    /// New area (e.g. `cli`, `docs`).
    #[arg(long, value_name = "VALUE")]
    pub area: Option<String>,

    /// New parent milestone: the ID or title of a milestone (remove it with `--unset milestone`).
    #[arg(long, value_name = "TASK")]
    pub milestone: Option<String>,

    /// New goal of a milestone.
    #[arg(long, value_name = "TEXT")]
    pub goal: Option<String>,

    /// New `why` field value: what the task is for.
    #[arg(long, value_name = "TEXT")]
    pub why: Option<String>,

    /// New `summary` field value: what the entry is about, in plain words for people (`--unset summary`
    /// removes it).
    #[arg(long, value_name = "TEXT")]
    pub summary: Option<String>,

    /// Keep the task above the target level on purpose, with the reason (`--unset final` removes it).
    #[arg(long = "final", value_name = "TEXT")]
    pub final_reason: Option<String>,

    /// New dependencies (comma-separated task IDs).
    #[arg(long, value_name = "IDS")]
    pub depends: Option<String>,

    /// New `files` field value.
    #[arg(long, value_name = "TEXT")]
    pub files: Option<String>,

    /// Add these entries to files (comma-separated), keeping the ones there; needs --note (R-SCOPE-6).
    #[arg(
        long,
        value_name = "ENTRIES",
        conflicts_with = "files",
        requires = "note"
    )]
    pub add_files: Option<String>,

    /// Why --add-files adds the entries; written as the note "files added: <entries> — <why>".
    #[arg(long, value_name = "TEXT", requires = "add_files")]
    pub note: Option<String>,

    /// New `read` field value: paths to look at but not change, separated by commas.
    #[arg(long, value_name = "TEXT")]
    pub read: Option<String>,

    /// New `problem` field value.
    #[arg(long, value_name = "TEXT")]
    pub problem: Option<String>,

    /// New `fix` field value.
    #[arg(long, value_name = "TEXT")]
    pub fix: Option<String>,

    /// New `steps` list: one step per line of the text, replacing the whole list.
    #[arg(long, value_name = "TEXT")]
    pub steps: Option<String>,

    /// New `accept` field value.
    #[arg(long, value_name = "TEXT")]
    pub accept: Option<String>,

    /// New `verify` field value: one command line that checks the task. It runs in PowerShell 7
    /// (`pwsh`), else Windows PowerShell, on Windows and in `sh -c` elsewhere, unless `verify_shell`
    /// in `todo.toml` names another shell; `todo verify <ID>` tries it at once.
    #[arg(long, value_name = "TEXT")]
    pub verify: Option<String>,

    /// New `commit` of a done task: a hash or `HEAD`; the commits must exist and, when the task has
    /// `files`, change nothing outside them (`--force` allows it), as for `done --commit`. Several are
    /// given with `--commit` again or separated by commas (R-SCOPE-8).
    #[arg(long, value_name = "HASH|HEAD", value_delimiter = ',')]
    pub commit: Vec<String>,

    /// Set any field with `key=value` (repeatable).
    #[arg(long = "field", value_name = "KEY=VALUE")]
    pub fields: Vec<String>,

    /// Remove a field by key (repeatable); `--unset milestone` makes the entry top-level.
    #[arg(long = "unset", value_name = "KEY")]
    pub unset: Vec<String>,
}

/// Runs `todo set <task> ...`.
pub fn run(args: Args, ctx: &Context, out: &mut Output) -> Result<()> {
    let parsed_fields = parse_field_pairs(&args.fields)?;
    let parsed_unsets = parse_unset_keys(&args.unset)?;

    let has_any = args.title.is_some()
        || args.priority.is_some()
        || args.difficulty.is_some()
        || args.task_type.is_some()
        || args.area.is_some()
        || args.milestone.is_some()
        || args.goal.is_some()
        || args.why.is_some()
        || args.summary.is_some()
        || args.final_reason.is_some()
        || args.depends.is_some()
        || args.files.is_some()
        || args.add_files.is_some()
        || args.read.is_some()
        || args.problem.is_some()
        || args.fix.is_some()
        || args.steps.is_some()
        || args.accept.is_some()
        || args.verify.is_some()
        || !args.commit.is_empty()
        || !parsed_fields.is_empty()
        || !parsed_unsets.is_empty();
    if !has_any {
        return Err(TodoError::new(
            ErrorCode::Usage,
            "no fields specified: pass at least one option such as --priority, --field, or --unset",
        ));
    }

    let resolved_title = resolve_opt_text_arg(args.title.as_deref())?;
    let resolved_goal = resolve_opt_text_arg(args.goal.as_deref())?;
    let resolved_why = resolve_opt_text_arg(args.why.as_deref())?;
    let resolved_summary = resolve_opt_text_arg(args.summary.as_deref())?;
    let resolved_final = resolve_opt_text_arg(args.final_reason.as_deref())?;
    let resolved_files = resolve_opt_text_arg(args.files.as_deref())?;
    let resolved_read = resolve_opt_text_arg(args.read.as_deref())?;
    let resolved_problem = resolve_opt_text_arg(args.problem.as_deref())?;
    let resolved_fix = resolve_opt_text_arg(args.fix.as_deref())?;
    let resolved_steps = resolve_opt_text_arg(args.steps.as_deref())?;
    let resolved_accept = resolve_opt_text_arg(args.accept.as_deref())?;
    let resolved_verify = resolve_opt_text_arg(args.verify.as_deref())?;

    if let Some(ref t) = resolved_title
        && t.trim().is_empty()
    {
        return Err(TodoError::new(
            ErrorCode::BadValue,
            "--title cannot be empty",
        ));
    }

    let resolved_commit = if args.commit.is_empty() {
        None
    } else {
        Some(checked_commits(ctx, &args.task, &args.commit)?)
    };

    // `--add-files` (R-SCOPE-6): the new `files` value (`None` when every entry is listed already) and the
    // note, written with the other changes.
    let added = match args.add_files.as_deref() {
        Some(add) => {
            if parsed_unsets.iter().any(|key| key == "files") {
                return Err(TodoError::new(
                    ErrorCode::Usage,
                    "--add-files cannot be combined with --unset files",
                ));
            }
            if parsed_fields
                .iter()
                .any(|(key, _)| key.trim().eq_ignore_ascii_case("files"))
            {
                return Err(TodoError::new(
                    ErrorCode::Usage,
                    "--add-files cannot be combined with --field files=...",
                ));
            }
            let note = args.note.as_deref().unwrap_or_default().trim();
            if note.is_empty() {
                return Err(TodoError::new(
                    ErrorCode::Usage,
                    "--note cannot be empty for --add-files",
                ));
            }
            Some(files_to_add(ctx, &args.task, add, note)?)
        }
        None => None,
    };

    // Same order as before: named options, then `--field` pairs, then `--unset`.
    let mut changes: Vec<SetChange<'_>> = Vec::new();
    if let Some(ref title) = resolved_title {
        changes.push(SetChange::Title(title));
    }
    let named = [
        ("priority", args.priority.as_ref()),
        ("difficulty", args.difficulty.as_ref()),
        ("type", args.task_type.as_ref()),
        ("area", args.area.as_ref()),
        ("milestone", args.milestone.as_ref()),
        ("goal", resolved_goal.as_ref()),
        ("why", resolved_why.as_ref()),
        ("summary", resolved_summary.as_ref()),
        ("final", resolved_final.as_ref()),
        ("depends", args.depends.as_ref()),
        ("files", resolved_files.as_ref()),
        ("read", resolved_read.as_ref()),
        ("problem", resolved_problem.as_ref()),
        ("fix", resolved_fix.as_ref()),
        ("steps", resolved_steps.as_ref()),
        ("accept", resolved_accept.as_ref()),
        ("verify", resolved_verify.as_ref()),
        ("commit", resolved_commit.as_ref()),
    ];
    for (key, value) in named {
        if let Some(value) = value {
            changes.push(SetChange::Field(key, value));
        }
    }
    if let Some((value, note_text)) = &added {
        if let Some(value) = value {
            changes.push(SetChange::Field("files", value));
        }
        changes.push(SetChange::Note(note_text));
    }
    for (key, value) in &parsed_fields {
        changes.push(if key == "title" {
            SetChange::Title(value)
        } else {
            SetChange::Field(key, value)
        });
    }
    changes.extend(parsed_unsets.iter().map(|k| SetChange::Unset(k)));
    let files_written = changes.iter().any(|change| {
        matches!(change, SetChange::Field(key, _) if key.trim().eq_ignore_ascii_case("files"))
    });

    let cfg = ctx.load_config()?;
    let res = edit_one_task(
        ctx,
        out,
        META.name,
        &args.task,
        &TaskOp::Set { changes: &changes },
        &cfg,
        None,
    )?;
    // Before the result is printed: a `--json` envelope carries only the warnings recorded so far.
    if resolved_verify.is_some() {
        warn_verify_line(out, &res.found.path, &cfg, &res.task);
    }
    if files_written {
        warn_files_folders(out, &res.found.path, &res.task);
    }
    report_task_ok(out, META.name, &res);
    Ok(())
}

/// Prints the warnings about the `verify` line of `task`, after `set` has written it (`R-CHECK-1`):
/// the same list `check` prints (`verify_line_warnings`), then `try it now: todo verify <ID>` when
/// there is one. A warning never changes the exit code, and the line stays written.
pub(crate) fn warn_verify_line(
    out: &mut Output,
    todo_path: &Path,
    cfg: &OpsConfig,
    task: &TaskJson,
) {
    let Some(line) = task.verify.as_deref() else {
        return;
    };
    let base = todo_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let files: Vec<&str> = task
        .files
        .as_deref()
        .map(raw_entries)
        .into_iter()
        .flatten()
        .collect();
    let warnings = verify_line_warnings(line, base, &files, &cfg.verify_shell, &cfg.verify_refuse);
    if warnings.is_empty() {
        return;
    }
    for warning in &warnings {
        out.warn(format!("{}: verify: {warning}", task.id));
    }
    out.warn(format!("try it now: todo verify {}", task.id));
}

/// Warns about each entry of the task's `files` that names an existing folder without the trailing `/`
/// (R-SCOPE-1, GitHub issue 14), and about each entry that is a remark, not a path. A warning never
/// changes the exit code, and the entry stays as written.
pub(crate) fn warn_files_folders(out: &mut Output, todo_path: &Path, task: &TaskJson) {
    let Some(files) = task.files.as_deref() else {
        return;
    };
    let base = todo_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    for entry in folder_entries_without_slash(files, base) {
        out.warn(format!(
            "{}: files: \"{entry}\" is a folder; write it as \"{entry}/\"",
            task.id
        ));
    }
    for (entry, path) in remark_entries(files, base) {
        out.warn(format!(
            "{}: files: \"{entry}\" is not a path; write it as \"{path}\"",
            task.id
        ));
    }
}

/// The entries of `files` that name an existing folder below `base` without the trailing `/` (R-SCOPE-1,
/// GitHub issue 14), as written. Patterns, entries that end in `/` or `\`, entries that are absolute or
/// leave `base`, and entries with nothing left (such as `.`) are skipped.
pub(crate) fn folder_entries_without_slash<'a>(files: &'a str, base: &Path) -> Vec<&'a str> {
    raw_entries(files)
        .filter(|entry| {
            let path = strip_line_suffix(entry);
            !path.contains('*')
                && !path.ends_with(['/', '\\'])
                && outside_folder_reason(entry).is_none()
                && ScopeEntry::parse(entry).is_some()
                && base.join(path).is_dir()
        })
        .collect()
}

/// The entries of `files` that are a remark, not a path (R-SCOPE-1, GitHub issue 15): each ends in `)`,
/// holds ` (`, and nothing by that name exists below `base`. Returns each entry with the text before its
/// last ` (`, trimmed.
pub(crate) fn remark_entries<'a>(files: &'a str, base: &Path) -> Vec<(&'a str, &'a str)> {
    let mut remarks = Vec::new();
    for entry in raw_entries(files) {
        if entry.ends_with(')')
            && let Some((path, _)) = entry.rsplit_once(" (")
            && !base.join(entry).exists()
            && !path.trim().is_empty()
        {
            remarks.push((entry, path.trim()));
        }
    }
    remarks
}

/// The full hashes of `raws`, joined with `, `, after checks like those of `done --commit` (`R-WRITE-4`,
/// `R-SCOPE-2`, `R-SCOPE-8`): the task is done, each commit exists, and together they change nothing
/// outside the task's `files` unless `--force` is given.
fn checked_commits(ctx: &Context, task_input: &str, raws: &[String]) -> Result<String> {
    let (found, cfg) = ctx.load_config_with_found()?;
    let git_dir = found.path.parent().filter(|p| !p.as_os_str().is_empty());
    let commits = resolve_commits(raws, git_dir)?;
    let bytes = read_file_with_snapshot(&found.path)?.bytes;
    let doc = parse_doc_for_write(&bytes, &file_label(&found.path), &cfg)?;
    let task = resolve_task_in_doc(&doc, task_input)?;
    let id = cfg.id_config.format_id(task.id);
    if task.status != Status::Done {
        return Err(TodoError::new(
            ErrorCode::BadValue,
            format!(
                "--commit corrects the commit of a done task, and {id} is {}",
                task.status.as_str()
            ),
        )
        .with_task(id));
    }
    let scope = scope_of_commits(&found.path, &cfg, &commits)?;
    check_done_commit(task, &cfg, &scope, ctx.force, &id)?;
    Ok(commits.join(", "))
}

/// The new `files` value and the note for `set --add-files` (R-SCOPE-6). The value is `None` when every
/// entry of `add` is already listed: `files` then stays as it is, and the note says so
/// (`files already listed: <entries> — <why>`). `add` must name a file, else a usage error (exit 2). An
/// entry that a task of another agent holds is refused with `FILES_BUSY` unless `--force` is given; with
/// `--force` the note names the holders.
fn files_to_add(
    ctx: &Context,
    task_input: &str,
    add: &str,
    note: &str,
) -> Result<(Option<String>, String)> {
    if raw_entries(add).find_map(ScopeEntry::parse).is_none() {
        return Err(TodoError::new(
            ErrorCode::Usage,
            "--add-files names no file",
        ));
    }
    ctx.require_agent()?;
    let (found, cfg) = ctx.load_config_with_found()?;
    let bytes = read_file_with_snapshot(&found.path)?.bytes;
    let doc = parse_doc_for_write(&bytes, &file_label(&found.path), &cfg)?;
    let task = resolve_task_in_doc(&doc, task_input)?;
    let id = cfg.id_config.format_id(task.id);

    let existing: Vec<&str> = declared_files(task.files.as_deref())
        .map(raw_entries)
        .into_iter()
        .flatten()
        .collect();
    // An entry is new when it differs from every entry listed, and from each entry kept before it.
    let mut seen: Vec<ScopeEntry> = existing
        .iter()
        .copied()
        .filter_map(ScopeEntry::parse)
        .collect();
    let mut kept: Vec<&str> = Vec::new();
    for raw in raw_entries(add) {
        let Some(entry) = ScopeEntry::parse(raw) else {
            continue;
        };
        if seen.contains(&entry) {
            continue;
        }
        seen.push(entry);
        kept.push(raw);
    }
    if kept.is_empty() {
        let entries: Vec<&str> = raw_entries(add).collect();
        let text = format!(
            "files already listed: {} \u{2014} {}",
            entries.join(", "),
            note.trim()
        );
        return Ok((None, text));
    }

    let kept_text = kept.join(", ");
    let added = parse_files(&kept_text);
    let holders = holders_of(
        &doc,
        &without_shared(added, &cfg.shared_files),
        task.id,
        ctx.agent.as_deref(),
        current_time(),
        &cfg,
        &cfg.shared_files,
    );
    let ids: Vec<String> = holders
        .iter()
        .map(|t| cfg.id_config.format_id(t.id))
        .collect();
    let suffix = if ids.is_empty() {
        String::new()
    } else if ctx.force {
        format!(" (forced: files held by {})", ids.join(", "))
    } else {
        return Err(TodoError::new(
            ErrorCode::FilesBusy,
            format!(
                "task {id} cannot add {kept_text}: {} holds it; pass --force to add it anyway",
                holders_text(&holders, &cfg)
            ),
        )
        .with_task(id)
        .with_detail("files_busy", json!(ids)));
    };

    let value = if existing.is_empty() {
        kept_text.clone()
    } else {
        format!("{}, {kept_text}", existing.join(", "))
    };
    let note_text = format!("files added: {kept_text} \u{2014} {}{suffix}", note.trim());
    Ok((Some(value), note_text))
}

fn parse_field_pairs(raw: &[String]) -> Result<Vec<(String, String)>> {
    let mut pairs = Vec::with_capacity(raw.len());
    for item in raw {
        let Some((k, v)) = item.split_once('=') else {
            return Err(TodoError::new(
                ErrorCode::Usage,
                format!("invalid --field {item:?}: expected KEY=VALUE"),
            ));
        };
        let key = k.trim().to_ascii_lowercase();
        if key.is_empty() {
            return Err(TodoError::new(
                ErrorCode::Usage,
                format!("invalid --field {item:?}: key cannot be empty"),
            ));
        }
        check_protected_key(&key, false)?;
        let resolved_v = resolve_text_arg(v)?;
        if key == "title" && resolved_v.trim().is_empty() {
            return Err(TodoError::new(ErrorCode::BadValue, "title cannot be empty"));
        }
        pairs.push((key, resolved_v));
    }
    Ok(pairs)
}

fn parse_unset_keys(raw: &[String]) -> Result<Vec<String>> {
    let mut keys = Vec::with_capacity(raw.len());
    for item in raw {
        let key = item.trim().to_ascii_lowercase();
        if key.is_empty() {
            return Err(TodoError::new(
                ErrorCode::Usage,
                "invalid --unset: key cannot be empty",
            ));
        }
        check_protected_key(&key, true)?;
        keys.push(key);
    }
    Ok(keys)
}

fn check_protected_key(key: &str, is_unset: bool) -> Result<()> {
    if matches!(key, "status" | "owner" | "claimed") {
        return Err(TodoError::new(
            ErrorCode::BadValue,
            format!("cannot change `{key}` with set; use status commands instead"),
        ));
    }
    if key == "note" {
        return Err(TodoError::new(
            ErrorCode::BadValue,
            "notes are append-only; use `todo note` instead",
        ));
    }
    if is_unset && key == "title" {
        return Err(TodoError::new(
            ErrorCode::BadValue,
            "cannot unset `title`; a task must have a title",
        ));
    }
    Ok(())
}
