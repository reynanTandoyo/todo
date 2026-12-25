//! `todo done` command: mark a task done with optional note and commit (T-024; R-WRITE-4, NFR-5),
//! after the task's `verify` command passed (T-158; R-VERIFY-1).

use std::path::Path;

use clap::Args as ClapArgs;

use crate::atomic::read_file_with_snapshot;
use crate::cli::{
    CheckState, CommandKind, CommandMeta, Context, edit_one_task, report_task_ready_checked,
    resolve_opt_text_arg,
};
use crate::doc::EntryKind;
use crate::error::{ErrorCode, Result, TodoError};
use crate::find::{FoundTodo, verify_folder};
use crate::ops::commit_files::{
    OtherCommit, other_tasks_head, resolve_commit, scope_of_commit, worktree_differences,
};
use crate::ops::identity::done_by;
use crate::ops::scope::{CommitScope, check_done_commit, check_done_committed};
use crate::ops::verify::{self, CheckOutcome};
use crate::ops::verify_lint::long_verify_pattern;
use crate::ops::{
    DoneCheck, OpsConfig, StatusCommand, TaskOp, VerifyWhen, file_label, parse_doc_for_write,
    resolve_task_in_doc, validate_done_from_blocked, validate_transition,
};
use crate::output::Output;
use crate::state::StateDir;

/// Metadata for the `done` command.
pub const META: CommandMeta = CommandMeta {
    name: "done",
    summary: "Mark a task done",
    kind: CommandKind::Write,
    details: "Marks the task `done`, sets the calling agent as `owner`, removes `claimed`, and appends a `done` note. If the task has a `verify` command, todo runs it first, outside the write lock, in the folder of TODO.md (in a linked worktree, the matching folder of that worktree); a pass also writes `verified: <date>`, and a failure refuses with `VERIFY_FAILED` (exit 1), leaves the task claimed and adds the note `verify failed — <last line>`; after `verify_attempts` failures the task is given back as `stuck`. With `verify_when = \"wave\"` the command runs later, with `todo verify --wave`. `--no-verify` skips the command and needs `--force`. `--defer-verify` (or `TODO_DEFER_VERIFY=1`) finishes the task without running the command and without `--force`: the task gets no `verified` line and the note `verify deferred`, and `todo verify --wave` runs the command later. When the task has `files` and git is available, the files that a `--commit` changed must lie inside them (`TODO.md` and the archive file always may), or `done` is refused with `OUT_OF_SCOPE` before any command runs; `--force` finishes it and records the files in a note. The task's files must also be in the commit as they are on disk: a changed or new file inside them that the commit does not hold refuses `done` with `UNCOMMITTED_CHANGES`, before the command runs and again after it passed; `--force` finishes it and records the files in a note. A task at or below the target level (`target_difficulty`, the lowest level by default) with `files` needs `--commit` while git is available. If `--commit` is given, `HEAD` is resolved via `git rev-parse` before the write lock is taken and unknown commits are refused when `git` is available. `--commit HEAD` is refused with `BAD_VALUE` when the subject of HEAD starts with the IDs of other tasks only and a commit of this task is among the newest 50; the message names that commit (R-SCOPE-7). When git can tell who did the work, records it as `by` (the author of `--commit`, otherwise the configured `user.name`, in both cases after `.mailmap`; never an email address); without git or a name, `by` is left out. Prints the task's `accept` line as a reminder.",
    examples: &[
        "todo done T-012 --agent agent-1",
        "todo done T-012 --agent agent-1 --note \"all checks pass\" --commit HEAD",
        "todo done T-012 --agent coordinator --force --note \"verified\"",
        "todo done T-012 --agent coordinator --force --no-verify --note \"checked by hand\"",
        "todo done T-012 --agent agent-1 --commit HEAD --defer-verify",
    ],
};

/// Arguments for `todo done`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// Task ID (e.g. `T-012`, `t12`, or `12`).
    #[arg(value_name = "TASK")]
    pub task: String,

    /// Optional note describing what was completed.
    #[arg(long, value_name = "TEXT")]
    pub note: Option<String>,

    /// Optional commit hash or `HEAD` to record in the `commit` field.
    #[arg(long, value_name = "HASH|HEAD")]
    pub commit: Option<String>,

    /// Skip the task's `verify` command; needs `--force`, and the note says the check was skipped.
    #[arg(long)]
    pub no_verify: bool,

    /// Finish the task without running its `verify` command, which `todo verify --wave` runs later;
    /// needs no `--force`. `TODO_DEFER_VERIFY=1` does the same for every `done`.
    #[arg(long, conflicts_with = "no_verify")]
    pub defer_verify: bool,

    /// Run a `verify` line that matches a long-build pattern of `verify_refuse` in `todo.toml`
    /// (a build or an install), which `done` otherwise refuses before running it.
    #[arg(long)]
    pub allow_long_verify: bool,

    /// Close a `blocked` task in one step: it is unblocked, claimed and finished under one lock, and
    /// a note records why it was blocked. Without it a blocked task is refused.
    #[arg(long)]
    pub from_blocked: bool,
}

/// Whether `TODO_DEFER_VERIFY` asks every `done` to defer its check (`1`, `true` or `yes`).
fn defer_verify_from_env() -> bool {
    std::env::var("TODO_DEFER_VERIFY").is_ok_and(|value| {
        matches!(
            value.trim().to_ascii_lowercase().as_str(),
            "1" | "true" | "yes"
        )
    })
}

/// What `done` does about the task's check, decided from the file before the lock is taken.
enum PlannedCheck {
    /// Nothing runs; the done change records this check (`NotChecked` or `Skipped`), and the
    /// output says what happened to it (R-VERIFY-3).
    Recorded(DoneCheck<'static>, CheckState),
    /// The command `command` of the task `id` runs first.
    Run { id: String, command: String },
}

/// Runs `todo done <task>`.
pub fn run(args: Args, ctx: &Context, out: &mut Output) -> Result<()> {
    if args.no_verify && !ctx.force {
        return Err(TodoError::new(
            ErrorCode::Usage,
            "--no-verify skips the task's verify command, so it needs --force",
        ));
    }

    // Resolve/verify `--commit` before taking the write lock (R-WRITE-4, NFR-5).
    let git_dir = ctx
        .file
        .as_deref()
        .and_then(Path::parent)
        .filter(|p| !p.as_os_str().is_empty());
    let (found, cfg) = ctx.load_config_with_found()?;
    // A task that already has a commit (it was given back after a failed check, then reopened)
    // keeps it: without `--commit` that commit is used again, and it is not checked against the
    // task's files a second time, because that was decided when it was recorded (R-WRITE-21).
    let recorded = recorded_commit(&found, &cfg, &args.task)?;
    let resolved_commit = match (args.commit.as_deref(), recorded.as_deref()) {
        (Some(raw), _) => Some(resolve_commit(raw, git_dir)?),
        (None, Some(old)) => Some(resolve_commit(old, git_dir)?),
        (None, None) => None,
    };
    // R-SCOPE-7: in a shared checkout HEAD may be the commit another worker has just made.
    let head_given = args
        .commit
        .as_deref()
        .is_some_and(|raw| raw.trim().eq_ignore_ascii_case("HEAD"));
    if head_given && !ctx.force {
        refuse_other_tasks_head(&found, &cfg, &args.task, git_dir)?;
    }
    let reuses_recorded = match (resolved_commit.as_deref(), recorded.as_deref()) {
        (Some(new), Some(old)) => new.starts_with(old) || old.starts_with(new),
        _ => false,
    };

    let resolved_note = resolve_opt_text_arg(args.note.as_deref())?;
    // Who did the work (R-WRITE-16); looked up before the lock, left out when git can't say.
    let by = done_by(
        found.path.parent().filter(|p| !p.as_os_str().is_empty()),
        resolved_commit.as_deref(),
    );
    // Which files the commit changed (R-SCOPE-2), also asked of git before the lock.
    let scope = if reuses_recorded {
        CommitScope::NoGit
    } else {
        scope_of_commit(&found.path, &cfg.archive_file, resolved_commit.as_deref())?
    };
    // The files the commit does not hold (R-SCOPE-3), also asked of git before the lock.
    let before = uncommitted_files(&found, &cfg, &scope, resolved_commit.as_deref())?;

    // The check runs outside the lock (R-LOCK-4); its result is written by the change below.
    let command: String;
    let (check, state, uncommitted) = match plan_check(
        ctx,
        &found,
        &cfg,
        &args,
        &scope,
        &before,
    )? {
        PlannedCheck::Recorded(check, state) => (check, state, before),
        PlannedCheck::Run { id, command: text } => {
            command = text;
            run_check_before_done(ctx, out, &found, &cfg, &args.task, &id, &command)?;
            // The command may have changed files, so git is asked once more (R-SCOPE-3).
            let after = uncommitted_files(&found, &cfg, &scope, resolved_commit.as_deref())?;
            (
                DoneCheck::Passed { command: &command },
                CheckState::Passed,
                after,
            )
        }
    };

    let op = TaskOp::Done {
        note: resolved_note.as_deref(),
        commit: resolved_commit.as_deref(),
        by: by.as_deref(),
        scope: &scope,
        uncommitted: &uncommitted,
        check,
        from_blocked: args.from_blocked,
    };
    let res = edit_one_task(ctx, out, META.name, &args.task, &op, &cfg, Some(found))?;
    report_task_ready_checked(out, META.name, &res, true, Some(state));
    Ok(())
}

/// The `commit` the task already has, if it has one (`None` for a task not found by `task_input`
/// is reported later, by the change itself).
fn recorded_commit(found: &FoundTodo, cfg: &OpsConfig, task_input: &str) -> Result<Option<String>> {
    let bytes = read_file_with_snapshot(&found.path)?.bytes;
    let doc = parse_doc_for_write(&bytes, &file_label(&found.path), cfg)?;
    Ok(resolve_task_in_doc(&doc, task_input)
        .ok()
        .and_then(|task| task.field_value("commit"))
        .map(|commit| commit.trim().to_string())
        .filter(|commit| !commit.is_empty()))
}

/// Refuses `--commit HEAD` when HEAD is the commit of other tasks and one of the newest 50 commits is
/// the task's own (R-SCOPE-7), before any command runs; the message names both commits. A task that is
/// not found, or an entry that is not a task, is left to the change itself.
fn refuse_other_tasks_head(
    found: &FoundTodo,
    cfg: &OpsConfig,
    task_input: &str,
    dir: Option<&Path>,
) -> Result<()> {
    let bytes = read_file_with_snapshot(&found.path)?.bytes;
    let doc = parse_doc_for_write(&bytes, &file_label(&found.path), cfg)?;
    let Ok(task) = resolve_task_in_doc(&doc, task_input) else {
        return Ok(());
    };
    if task.kind() != EntryKind::Task {
        return Ok(());
    }
    let id = cfg.id_config.format_id(task.id);
    let Some(other) = other_tasks_head(dir, task.id, &cfg.id_config) else {
        return Ok(());
    };
    let OtherCommit {
        head,
        head_subject,
        own,
        own_subject,
    } = other;
    Err(TodoError::new(
        ErrorCode::BadValue,
        format!(
            "HEAD is {head}, the commit of another task (\"{head_subject}\"); the newest commit of {id} is {own} (\"{own_subject}\"): pass --commit {own}, or --commit {head} to record HEAD all the same"
        ),
    )
    .with_task(id)
    .with_detail("head_commit", serde_json::json!(head))
    .with_detail("own_commit", serde_json::json!(own)))
}

/// The files of the task's folder that the commit `commit` does not hold (R-SCOPE-3), asked of git
/// in the folder where the `verify` command runs. Without git, or without a commit, there is nothing
/// to ask, and the list is empty. `TODO.md` and the archive file never count.
fn uncommitted_files(
    found: &FoundTodo,
    cfg: &OpsConfig,
    scope: &CommitScope,
    commit: Option<&str>,
) -> Result<Vec<String>> {
    if matches!(scope, CommitScope::NoGit) {
        return Ok(Vec::new());
    }
    let Some(commit) = commit else {
        return Ok(Vec::new());
    };
    let cwd = std::env::current_dir().unwrap_or_default();
    let folder = verify_folder(found, &cwd);
    let todo_name = found
        .path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    worktree_differences(
        &folder,
        commit,
        &[todo_name.as_str(), cfg.archive_file.as_str()],
    )
}

/// Decides, from a read of `TODO.md` that takes no lock, what `done` does about the task's check.
///
/// A change the rules refuse (R-WRITE-9) is refused here, before any command runs, and a file that
/// the write would refuse is refused the same way.
fn plan_check(
    ctx: &Context,
    found: &FoundTodo,
    cfg: &OpsConfig,
    args: &Args,
    scope: &CommitScope,
    uncommitted: &[String],
) -> Result<PlannedCheck> {
    let (no_verify, defer_verify) = (args.no_verify, args.defer_verify || defer_verify_from_env());
    let bytes = read_file_with_snapshot(&found.path)?.bytes;
    let label = file_label(&found.path);
    let doc = parse_doc_for_write(&bytes, &label, cfg)?;
    let task = resolve_task_in_doc(&doc, &args.task)?;
    let id = cfg.id_config.format_id(task.id);
    if args.from_blocked {
        validate_done_from_blocked(task, ctx.require_agent()?, ctx.force, &id)?;
    } else {
        validate_transition(
            task,
            StatusCommand::Done,
            ctx.require_agent()?,
            ctx.force,
            &id,
        )?;
    }
    // R-SCOPE-2 before any command: a commit outside the task's files, or a missing commit, is
    // refused here. The change checks it again under the lock.
    check_done_commit(task, cfg, scope, ctx.force, &id)?;
    // R-SCOPE-3 before any command: the commit must hold the task's files as they are on disk. The
    // change checks the same list again under the lock.
    check_done_committed(task, uncommitted, ctx.force, &id)?;

    let Some(verify_line) = task.verify.as_deref() else {
        return Ok(PlannedCheck::Recorded(
            DoneCheck::NotChecked,
            CheckState::NoCommand,
        ));
    };
    if no_verify {
        return Ok(PlannedCheck::Recorded(
            DoneCheck::Skipped,
            CheckState::Skipped,
        ));
    }
    if !cfg.verify_enabled {
        return Ok(PlannedCheck::Recorded(
            DoneCheck::NotChecked,
            CheckState::Off,
        ));
    }
    if verify::is_manual(verify_line) {
        return Ok(PlannedCheck::Recorded(
            DoneCheck::Manual,
            CheckState::Manual,
        ));
    }
    if cfg.verify_when == VerifyWhen::Wave {
        return Ok(PlannedCheck::Recorded(
            DoneCheck::NotChecked,
            CheckState::Waiting,
        ));
    }
    if defer_verify {
        return Ok(PlannedCheck::Recorded(
            DoneCheck::Deferred,
            CheckState::Deferred,
        ));
    }
    if !args.allow_long_verify
        && let Some(pattern) = long_verify_pattern(verify_line, &cfg.verify_refuse)
    {
        return Err(TodoError::new(
            ErrorCode::VerifyTooLong,
            format!(
                "the verify line of {id} matches the long-build pattern \"{pattern}\" (verify_refuse), so it was not run; pass --allow-long-verify to run it, --defer-verify to run it later with todo verify --wave, or --no-verify --force to skip it"
            ),
        )
        .with_task(id)
        .with_detail("pattern", serde_json::json!(pattern)));
    }
    Ok(PlannedCheck::Run {
        id,
        command: verify_line.to_string(),
    })
}

/// Runs the check of a task before `done` writes it. A pass returns `Ok`. A failure is written as
/// its own change (the attempt, or the give-back as `stuck`) and then refused with `VERIFY_FAILED`;
/// a check that could not run is refused with `VERIFY_NOT_RUN`, and nothing is written.
fn run_check_before_done(
    ctx: &Context,
    out: &mut Output,
    found: &FoundTodo,
    cfg: &OpsConfig,
    task_input: &str,
    id: &str,
    command: &str,
) -> Result<()> {
    let cwd = std::env::current_dir().unwrap_or_default();
    let folder = verify_folder(found, &cwd);
    let state = StateDir::from_found(found)?;
    let log = verify::log_path(state.path(), id);
    match verify::run_check(cfg, command, &folder, &log)? {
        CheckOutcome::Passed => Ok(()),
        CheckOutcome::NotRun { reason } => Err(verify::not_run_error(id, &reason)),
        CheckOutcome::Failed(failure) => {
            let op = TaskOp::VerifyFailed {
                command,
                last_line: &failure.last_line,
            };
            let res = edit_one_task(
                ctx,
                out,
                META.name,
                task_input,
                &op,
                cfg,
                Some(found.clone()),
            )?;
            if !out.is_json() {
                for line in &failure.tail {
                    out.info(line);
                }
            }
            let message = if res.task.status == "blocked" {
                format!(
                    "verify of {id} failed, so {id} is given back to the planner as stuck: {}",
                    failure.last_line
                )
            } else {
                format!(
                    "verify of {id} failed ({}), so {id} is not done and stays claimed: {}",
                    verify::exit_text(&failure),
                    failure.last_line
                )
            };
            Err(verify::failure_error(id, &failure, message))
        }
    }
}
