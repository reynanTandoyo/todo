//! `todo verify` command: run one task's `verify` command without changing anything, or check the
//! whole wave of finished tasks and record the results (T-158; R-VERIFY-1, R-VERIFY-2).

use std::path::{Path, PathBuf};

use clap::Args as ClapArgs;
use serde::Serialize;

use crate::atomic::read_file_with_snapshot;
use crate::cli::{CommandKind, CommandMeta, Context, edit_one_task};
use crate::doc::{Document, Status};
use crate::error::{ErrorCode, ExitCode, Result, TodoError};
use crate::find::{FoundTodo, verify_folder};
use crate::ops::verify::{self, CheckOutcome, Failure};
use crate::ops::{OpsConfig, TaskOp, file_label, parse_doc_for_write, resolve_task_in_doc};
use crate::output::Output;
use crate::state::StateDir;

/// Metadata for the `verify` command.
pub const META: CommandMeta = CommandMeta {
    name: "verify",
    summary: "Run a task's verify command, or the checks of a finished wave",
    kind: CommandKind::Write,
    details: "`verify <task>` runs the task's `verify` command through `verify_shell`, outside the write lock, and changes nothing in TODO.md; the output goes to `verify/<ID>.log` in the state folder. `verify --wave` runs the command of every done task that has `verify` and no `verified` line, one after another in file order, and writes each result under its own lock: a pass writes `verified`; a failure reopens the task and gives it back as `stuck`, with the last lines of the output as the problem. `verify --retry-given-back` runs the current `verify` command of every task that a failed check gave back and that is still blocked (`list --given-back` shows them); a pass makes the task done again with the commit it already has, owned by the calling agent and with a `verified` line, so no `--commit` and no `--force` is needed; a failure changes nothing. Both forms print the tasks that passed, the tasks that failed and the tasks given back, and exits 1 when any failed. `--only <IDS>` (comma-separated, or repeated) limits `--wave` and `--retry-given-back` to those tasks: nothing else is run, reopened or given back, and only a claim on a listed task refuses the run. `--dry-run` lists what would run and changes nothing. `verify --mark-verified --before <ID> --note <TEXT>` (or `--only <IDS>`) writes the `verified` line and a note on the done tasks that have a `verify` command and no `verified` line, without running anything; for tasks finished before waves were used. Without `--only`, `--wave` refuses to start while any task is claimed (`ALREADY_CLAIMED`) unless `--force` is given. With `verify = false` in todo.toml, both exit 5 with `VERIFY_NOT_RUN`.",
    examples: &[
        "todo verify T-012 --agent planner",
        "todo verify --wave --agent planner",
        "todo verify --retry-given-back --agent planner",
        "todo verify --wave --only T-1034,T-1035 --agent planner",
        "todo verify --wave --only T-1034 --dry-run",
        "todo verify --mark-verified --before T-989 --note \"finished before verify --wave\" --agent planner",
    ],
};

/// Arguments for `todo verify`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// Task ID whose `verify` command runs (e.g. `T-012`, `t12`, or `12`); TODO.md is not changed.
    #[arg(
        value_name = "TASK",
        conflicts_with_all = ["wave", "retry_given_back", "mark_verified", "only"],
        required_unless_present_any = ["wave", "retry_given_back", "mark_verified"]
    )]
    pub task: Option<String>,

    /// Check every done task that has a `verify` command and no `verified` line.
    #[arg(long, conflicts_with_all = ["retry_given_back", "mark_verified"])]
    pub wave: bool,

    /// Run the `verify` command of every task that a failed check gave back and that is still
    /// blocked, and make each one that passes done again with its recorded commit.
    #[arg(long, conflicts_with = "mark_verified")]
    pub retry_given_back: bool,

    /// Limit `--wave`, `--retry-given-back` or `--mark-verified` to these tasks (comma-separated, or
    /// repeat the flag). Other tasks are never run, reopened or given back.
    #[arg(long, value_name = "IDS", value_delimiter = ',')]
    pub only: Vec<String>,

    /// Write `verified` on done tasks that have a `verify` command and no `verified` line, without
    /// running anything. Needs `--before` or `--only`, and `--note`.
    #[arg(long, requires = "note")]
    pub mark_verified: bool,

    /// With `--mark-verified`: only tasks whose number is lower than this task's.
    #[arg(long, value_name = "TASK", requires = "mark_verified")]
    pub before: Option<String>,

    /// With `--mark-verified`: why the checks are taken as made; recorded in each note.
    #[arg(long, value_name = "TEXT", requires = "mark_verified")]
    pub note: Option<String>,
}

/// JSON of a single check that passed.
#[derive(Serialize)]
struct PassedJson<'a> {
    task: &'a str,
    passed: bool,
    log: String,
}

/// JSON of one failed check of a wave.
#[derive(Serialize)]
struct FailedJson<'a> {
    task: &'a str,
    exit_code: Option<i32>,
    last_line: &'a str,
    timed_out: bool,
    log: String,
}

/// JSON of a whole wave check (`todo.verify.v1`).
#[derive(Serialize)]
struct WaveJson<'a> {
    checked: usize,
    passed: &'a [String],
    failed: Vec<FailedJson<'a>>,
    given_back: &'a [String],
    /// Tasks whose `verify` line is a hand check: not run, not given back (`R-VERIFY-7`).
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    manual: &'a [String],
}

/// Runs `todo verify <task>` or `todo verify --wave`.
pub fn run(args: Args, ctx: &Context, out: &mut Output) -> Result<()> {
    let (found, cfg) = ctx.find_todo_and_config(out)?;
    if !cfg.verify_enabled {
        return Err(TodoError::new(
            ErrorCode::VerifyNotRun,
            "verify commands are off: verify = false in todo.toml",
        ));
    }
    if args.mark_verified {
        return mark_verified(ctx, out, &found, &cfg, &args);
    }
    match args.task {
        Some(task) => check_one(out, &found, &cfg, &task),
        None => check_wave(ctx, out, &found, &cfg, args.retry_given_back, &args.only),
    }
}

/// `todo verify <task>`: runs the command and reports it. Writes nothing to TODO.md.
fn check_one(out: &mut Output, found: &FoundTodo, cfg: &OpsConfig, task_input: &str) -> Result<()> {
    let (id, command) = read_verify_line(found, cfg, task_input)?;
    if verify::is_manual(&command) {
        return Err(verify::not_run_error(
            &id,
            "its verify line is a hand check (it starts with manual), not a command",
        ));
    }
    let log = log_of(found, &id)?;
    match run_in_folder(found, cfg, &command, &log)? {
        CheckOutcome::Passed => {
            if out.is_json() {
                out.emit_json_ok(
                    META.name,
                    &PassedJson {
                        task: &id,
                        passed: true,
                        log: log.display().to_string(),
                    },
                );
            } else {
                out.write_line(&format!("{id}: verify passed (output in {})", log.display()));
            }
            Ok(())
        }
        CheckOutcome::NotRun { reason } => Err(verify::not_run_error(&id, &reason)),
        CheckOutcome::Failed(failure) => {
            if !out.is_json() {
                for line in &failure.tail {
                    out.info(line);
                }
            }
            let message = format!(
                "verify of {id} failed ({}): {}",
                verify::exit_text(&failure),
                failure.last_line
            );
            Err(verify::failure_error(&id, &failure, message))
        }
    }
}

/// `todo verify --wave`: checks every done task with `verify` and no `verified`, in file order.
///
/// With `retry`, it instead runs the check of every task that a failed check gave back, and a pass
/// makes the task done again (`R-VERIFY-5`); a failure writes nothing.
fn check_wave(
    ctx: &Context,
    out: &mut Output,
    found: &FoundTodo,
    cfg: &OpsConfig,
    retry: bool,
    only: &[String],
) -> Result<()> {
    crate::cli::emit_find_notices(found, out);
    let quiet = without_notices(found);
    let bytes = read_file_with_snapshot(&found.path)?.bytes;
    let doc = parse_doc_for_write(&bytes, &file_label(&found.path), cfg)?;

    // Refused while a worker may still be editing (R-VERIFY-2); `--force` runs anyway.
    let only_ids = resolve_only(&doc, cfg, only)?;
    let in_scope = |id: &str| only_ids.as_ref().is_none_or(|ids| ids.iter().any(|x| x == id));
    let claimed: Vec<String> = doc
        .tasks
        .iter()
        .filter(|task| task.status == Status::Claimed)
        .map(|task| cfg.id_config.format_id(task.id))
        .filter(|id| in_scope(id))
        .collect();
    if !claimed.is_empty() && !ctx.force {
        return Err(TodoError::new(
            ErrorCode::AlreadyClaimed,
            format!(
                "{} task(s) are claimed, so a worker may still be editing: {}; wait for them, or pass --force",
                claimed.len(),
                claimed.join(", ")
            ),
        )
        .with_candidates(claimed));
    }

    let pending: Vec<(String, String)> = doc
        .tasks
        .iter()
        .filter(|task| in_scope(&cfg.id_config.format_id(task.id)))
        .filter(|task| {
            if retry {
                task.is_given_back_by_verify() && task.verify.is_some()
            } else {
                verify::awaits_verified(task)
            }
        })
        .filter_map(|task| {
            let command = task.verify.clone()?;
            Some((cfg.id_config.format_id(task.id), command))
        })
        .collect();

    if ctx.dry_run {
        let ids: Vec<String> = pending.iter().map(|(id, _)| id.clone()).collect();
        return report_dry_run(out, "would_check", "check", &ids);
    }

    // A hand check is never run and never given back (R-VERIFY-7); it is listed.
    let manual: Vec<String> = doc
        .tasks
        .iter()
        .filter(|task| in_scope(&cfg.id_config.format_id(task.id)))
        .filter(|task| {
            let hand = task.verify.as_deref().is_some_and(verify::is_manual);
            if retry {
                hand && task.is_given_back_by_verify()
            } else {
                hand && task.status == Status::Done && task.field_value("verified").is_none()
            }
        })
        .map(|task| cfg.id_config.format_id(task.id))
        .collect();

    let mut passed: Vec<String> = Vec::new();
    let mut failed: Vec<(String, Failure)> = Vec::new();
    for (id, command) in &pending {
        let log = log_of(found, id)?;
        match run_in_folder(found, cfg, command, &log)? {
            CheckOutcome::Passed => {
                let op = if retry {
                    TaskOp::VerifyRetryPassed { command }
                } else {
                    TaskOp::VerifyPassed { command }
                };
                edit_one_task(ctx, out, META.name, id, &op, cfg, Some(quiet.clone()))?;
                passed.push(id.clone());
            }
            CheckOutcome::Failed(failure) => {
                if !retry {
                    let note_text = failure.note_text();
                    let op = TaskOp::VerifyWaveFailed {
                        command,
                        last_line: &note_text,
                    };
                    edit_one_task(ctx, out, META.name, id, &op, cfg, Some(quiet.clone()))?;
                }
                failed.push((id.clone(), failure));
            }
            CheckOutcome::NotRun { reason } => return Err(verify::not_run_error(id, &reason)),
        }
    }

    let given_back: Vec<String> = if retry {
        Vec::new()
    } else {
        failed.iter().map(|(id, _)| id.clone()).collect()
    };
    if out.is_json() {
        let json = WaveJson {
            checked: pending.len(),
            passed: &passed,
            failed: failed
                .iter()
                .map(|(id, failure)| FailedJson {
                    task: id,
                    exit_code: failure.exit_code,
                    last_line: &failure.last_line,
                    timed_out: failure.timed_out,
                    log: failure.log.display().to_string(),
                })
                .collect(),
            given_back: &given_back,
            manual: &manual,
        };
        out.emit_json_ok(META.name, &json);
    } else if pending.is_empty() && retry && manual.is_empty() {
        out.write_line("nothing to retry: no blocked task was given back by a failed check");
    } else if pending.is_empty() && manual.is_empty() {
        out.write_line("nothing to check: no done task has a verify command and no verified line");
    } else {
        let what = if retry { "given-back" } else { "done" };
        if !pending.is_empty() {
            out.write_line(&format!("checked {} {what} task(s)", pending.len()));
        }
        if !passed.is_empty() && retry {
            out.write_line(&format!("passed, done again: {}", passed.join(", ")));
        } else if !passed.is_empty() {
            out.write_line(&format!("passed: {}", passed.join(", ")));
        }
        for (id, failure) in &failed {
            out.write_line(&format!("failed: {id}: {}", failure.last_line));
        }
        if !given_back.is_empty() {
            out.write_line(&format!(
                "given back (blocked, as stuck): {}",
                given_back.join(", ")
            ));
        }
        if !manual.is_empty() {
            out.write_line(&format!(
                "manual (hand check, not run): {}",
                manual.join(", ")
            ));
        }
    }
    if !failed.is_empty() {
        out.set_exit(ExitCode::Refused);
    }
    Ok(())
}

/// The canonical IDs named by `--only`, or `None` when the flag is absent. An unknown ID is refused
/// before anything runs.
fn resolve_only(doc: &Document, cfg: &OpsConfig, only: &[String]) -> Result<Option<Vec<String>>> {
    if only.is_empty() {
        return Ok(None);
    }
    let mut ids = Vec::with_capacity(only.len());
    for input in only {
        let task = resolve_task_in_doc(doc, input.trim())?;
        ids.push(cfg.id_config.format_id(task.id));
    }
    Ok(Some(ids))
}

/// `--dry-run`: what would run or be written, and nothing else.
fn report_dry_run(out: &mut Output, key: &str, verb: &str, ids: &[String]) -> Result<()> {
    if out.is_json() {
        out.emit_json_ok(META.name, &serde_json::json!({ "dry_run": true, key: ids }));
    } else if ids.is_empty() {
        out.write_line(&format!("dry run: no task to {verb}"));
    } else {
        out.write_line(&format!("dry run: would {verb} {} task(s): {}", ids.len(), ids.join(", ")));
    }
    Ok(())
}

/// `todo verify --mark-verified`: writes `verified` and a note on done tasks that have a `verify`
/// command and no `verified` line, without running anything (`R-VERIFY-6`).
fn mark_verified(
    ctx: &Context,
    out: &mut Output,
    found: &FoundTodo,
    cfg: &OpsConfig,
    args: &Args,
) -> Result<()> {
    crate::cli::emit_find_notices(found, out);
    let quiet = without_notices(found);
    let bytes = read_file_with_snapshot(&found.path)?.bytes;
    let doc = parse_doc_for_write(&bytes, &file_label(&found.path), cfg)?;
    if args.before.is_none() && args.only.is_empty() {
        return Err(TodoError::new(
            ErrorCode::Usage,
            "--mark-verified needs --before <TASK> or --only <IDS>, so it never marks every task",
        ));
    }
    let note = args.note.as_deref().map(str::trim).unwrap_or_default();
    if note.is_empty() {
        return Err(TodoError::new(ErrorCode::Usage, "--note cannot be empty for --mark-verified"));
    }
    let before = match args.before.as_deref() {
        Some(input) => Some(resolve_task_in_doc(&doc, input)?.id),
        None => None,
    };
    let only_ids = resolve_only(&doc, cfg, &args.only)?;
    let ids: Vec<String> = doc
        .tasks
        .iter()
        .filter(|task| verify::awaits_verified(task))
        .filter(|task| before.is_none_or(|limit| task.id.number() < limit.number()))
        .map(|task| cfg.id_config.format_id(task.id))
        .filter(|id| only_ids.as_ref().is_none_or(|ids| ids.contains(id)))
        .collect();
    if ctx.dry_run {
        return report_dry_run(out, "would_mark", "mark", &ids);
    }
    for id in &ids {
        let op = TaskOp::VerifyMarked { note };
        edit_one_task(ctx, out, META.name, id, &op, cfg, Some(quiet.clone()))?;
    }
    if out.is_json() {
        out.emit_json_ok(META.name, &serde_json::json!({ "marked": ids }));
    } else if ids.is_empty() {
        out.write_line("nothing to mark: no done task matches");
    } else {
        out.write_line(&format!("marked {} task(s) as verified: {}", ids.len(), ids.join(", ")));
    }
    Ok(())
}

/// The task's canonical ID and its `verify` command. A task without one has nothing to run.
fn read_verify_line(found: &FoundTodo, cfg: &OpsConfig, task_input: &str) -> Result<(String, String)> {
    let bytes = read_file_with_snapshot(&found.path)?.bytes;
    let doc = parse_doc_for_write(&bytes, &file_label(&found.path), cfg)?;
    let task = resolve_task_in_doc(&doc, task_input)?;
    let id = cfg.id_config.format_id(task.id);
    match task.verify.clone() {
        Some(command) => Ok((id, command)),
        None => Err(TodoError::new(
            ErrorCode::MissingField,
            format!("{id} has no verify command"),
        )
        .with_task(id)),
    }
}

/// Runs one command in the folder of the task's worktree (R-VERIFY-1).
fn run_in_folder(
    found: &FoundTodo,
    cfg: &OpsConfig,
    command: &str,
    log: &Path,
) -> Result<CheckOutcome> {
    let cwd = std::env::current_dir().unwrap_or_default();
    let folder = verify_folder(found, &cwd);
    verify::run_check(cfg, command, &folder, log)
}

/// The log file of a task's check, `verify/<ID>.log` in the state folder (R-VERIFY-1).
fn log_of(found: &FoundTodo, id: &str) -> Result<PathBuf> {
    let state = StateDir::from_found(found)?;
    Ok(verify::log_path(state.path(), id))
}

/// `found` without the notices and warnings of its discovery, which were printed once already.
fn without_notices(found: &FoundTodo) -> FoundTodo {
    let mut quiet = found.clone();
    quiet.notice = None;
    quiet.warnings.clear();
    quiet
}
