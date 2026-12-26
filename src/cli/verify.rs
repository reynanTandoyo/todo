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
    details: "`verify <task>` runs the task's `verify` command through `verify_shell`, outside the write lock, and changes nothing in TODO.md; the output goes to `verify/<ID>.log` in the state folder. `verify --wave` runs the command of every done task that has `verify` and no `verified` line, one after another in file order, running each distinct command once for all the tasks that have it (R-VERIFY-9) and printing how long each run took, and writes each result under its own lock: a pass writes `verified`; a failure reopens the task and gives it back as `stuck`, with the last lines of the output as the problem. `--jobs <N>`, or `verify_jobs` in todo.toml (default 1), runs at most N distinct commands at once and writes each result as its run ends; commands that share a build folder, such as two cargo test runs, wait for each other there. `verify --retry-given-back` runs the current `verify` command of every task that a failed check gave back and that is still blocked (`list --given-back` shows them); a pass makes the task done again with the commit it already has, owned by the calling agent and with a `verified` line, so no `--commit` and no `--force` is needed; a failure changes nothing. Both forms print the tasks that passed, the tasks that failed and the tasks given back, and exits 1 when any failed. `--only <IDS>` (comma-separated, or repeated) limits `--wave` and `--retry-given-back` to those tasks: nothing else is run, reopened or given back, and only a claim on a listed task refuses the run. `--dry-run` lists what would run and changes nothing. `verify --mark-verified --before <ID> --note <TEXT>` (or `--only <IDS>`) writes the `verified` line and a note on the done tasks that have a `verify` command and no `verified` line, without running anything; for tasks finished before waves were used. Without `--only`, `--wave` refuses to start while any task is claimed (`ALREADY_CLAIMED`) unless `--force` is given. With `verify = false` in todo.toml, both exit 5 with `VERIFY_NOT_RUN`.",
    examples: &[
        "todo verify T-012 --agent planner",
        "todo verify --wave --agent planner",
        "todo verify --wave --jobs 4 --agent planner",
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
        conflicts_with_all = ["wave", "retry_given_back", "mark_verified", "only", "jobs"],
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

    /// Run at most N distinct verify commands at once (with --wave or --retry-given-back); overrides
    /// verify_jobs in todo.toml (default 1).
    #[arg(
        long,
        value_name = "N",
        value_parser = clap::value_parser!(u64).range(1..),
        conflicts_with = "mark_verified"
    )]
    pub jobs: Option<u64>,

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
    /// One object per command run, in the order the runs happened (R-VERIFY-9).
    runs: Vec<RunJson>,
    /// Tasks whose `verify` line is a hand check: not run, not given back (`R-VERIFY-7`).
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    manual: &'a [String],
}

/// One distinct verify command of a wave and the tasks whose line it is (R-VERIFY-9).
struct Group {
    command: String,
    ids: Vec<String>,
}

/// JSON of one command run of a wave (R-VERIFY-9).
#[derive(Serialize)]
struct RunJson {
    tasks: Vec<String>,
    command: String,
    passed: bool,
    seconds: f64,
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
        None => check_wave(
            ctx,
            out,
            &found,
            &cfg,
            args.retry_given_back,
            &args.only,
            args.jobs,
        ),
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
                out.write_line(&format!(
                    "{id}: verify passed (output in {})",
                    log.display()
                ));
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
    jobs: Option<u64>,
) -> Result<()> {
    crate::cli::emit_find_notices(found, out);
    let quiet = without_notices(found);
    let bytes = read_file_with_snapshot(&found.path)?.bytes;
    let doc = parse_doc_for_write(&bytes, &file_label(&found.path), cfg)?;

    // Refused while a worker may still be editing (R-VERIFY-2); `--force` runs anyway.
    let only_ids = resolve_only(&doc, cfg, only)?;
    let in_scope = |id: &str| {
        only_ids
            .as_ref()
            .is_none_or(|ids| ids.iter().any(|x| x == id))
    };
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

    let cwd = std::env::current_dir().unwrap_or_default();
    let folder = verify_folder(found, &cwd);
    let groups = group_by_command(&pending);
    let jobs = usize::try_from(jobs.unwrap_or(cfg.verify_jobs).max(1)).unwrap_or(usize::MAX);
    let mut passed: Vec<String> = Vec::new();
    let mut failed: Vec<(String, Failure)> = Vec::new();
    let mut runs: Vec<RunJson> = Vec::new();
    if jobs == 1 || groups.len() <= 1 {
        for group in &groups {
            let (outcome, seconds) = run_group(found, cfg, &folder, group)?;
            record_group(
                ctx,
                out,
                found,
                cfg,
                &quiet,
                retry,
                group,
                outcome,
                seconds,
                &mut passed,
                &mut failed,
                &mut runs,
            )?;
        }
    } else {
        run_at_once(
            &groups,
            jobs,
            |group| run_group(found, cfg, &folder, group),
            |index, (outcome, seconds)| {
                record_group(
                    ctx,
                    out,
                    found,
                    cfg,
                    &quiet,
                    retry,
                    &groups[index],
                    outcome,
                    seconds,
                    &mut passed,
                    &mut failed,
                    &mut runs,
                )
            },
        )?;
    }
    // The summary lists stay in file order, whatever order the runs ended in (R-VERIFY-9).
    let position = |id: &str| pending.iter().position(|(pending_id, _)| pending_id == id);
    passed.sort_by_key(|id| position(id.as_str()));
    failed.sort_by_key(|(id, _)| position(id.as_str()));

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
            runs,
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
            out.write_line(&format!(
                "checked {} {what} task(s) with {} command(s)",
                pending.len(),
                groups.len()
            ));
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

/// The tasks to run, grouped by their verify command compared after trimming, in the order of each
/// command's first task (R-VERIFY-9).
fn group_by_command(pending: &[(String, String)]) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for (id, command) in pending {
        let command = command.trim();
        match groups.iter_mut().find(|group| group.command == command) {
            Some(group) => group.ids.push(id.clone()),
            None => groups.push(Group {
                command: command.to_string(),
                ids: vec![id.clone()],
            }),
        }
    }
    groups
}

/// Runs one group's command in `folder`, writing the output to the log of its first task and a copy
/// to the log of each other task; returns the outcome and the seconds it took (R-VERIFY-9).
fn run_group(
    found: &FoundTodo,
    cfg: &OpsConfig,
    folder: &Path,
    group: &Group,
) -> Result<(CheckOutcome, f64)> {
    let Some(first) = group.ids.first() else {
        return Err(TodoError::new(
            ErrorCode::VerifyNotRun,
            "a verify group without tasks",
        ));
    };
    let log = log_of(found, first)?;
    let started = std::time::Instant::now();
    let outcome = verify::run_check(cfg, &group.command, folder, &log)?;
    let seconds = started.elapsed().as_secs_f64();
    // A command that could not run wrote no log, so there is nothing to copy.
    if matches!(outcome, CheckOutcome::NotRun { .. }) {
        return Ok((outcome, seconds));
    }
    for id in group.ids.iter().skip(1) {
        let target = log_of(found, id)?;
        std::fs::copy(&log, &target).map_err(|e| {
            TodoError::new(
                ErrorCode::WriteFailed,
                format!("could not copy {} to the log of {id}: {e}", log.display()),
            )
        })?;
    }
    Ok((outcome, seconds))
}

/// Runs the groups with at most `jobs` of them at once, and passes each result to `record` as its run
/// ends, with the index of its group (R-VERIFY-9). `record` runs on the calling thread, so the writes
/// to TODO.md never overlap. The first error stops the loop; the runs still going finish before this
/// returns, because the scope waits for them.
fn run_at_once<R, G>(groups: &[Group], jobs: usize, run: R, mut record: G) -> Result<()>
where
    R: Fn(&Group) -> Result<(CheckOutcome, f64)> + Sync,
    G: FnMut(usize, (CheckOutcome, f64)) -> Result<()>,
{
    let (tx, rx) = std::sync::mpsc::channel::<(usize, Result<(CheckOutcome, f64)>)>();
    // Kept only while groups are still to start: once the last thread holds the sender, a thread
    // that panics closes the channel, and `recv` returns an error instead of waiting forever.
    let mut sender = Some(tx);
    std::thread::scope(|scope| -> Result<()> {
        let run = &run;
        let mut next = 0;
        let mut running = 0;
        while next < groups.len() || running > 0 {
            while running < jobs && next < groups.len() {
                let index = next;
                let tx = sender.clone();
                scope.spawn(move || {
                    let result = run(&groups[index]);
                    if let Some(tx) = tx {
                        let _ = tx.send((index, result));
                    }
                });
                next += 1;
                running += 1;
            }
            if next == groups.len() {
                sender = None;
            }
            let (index, result) = rx.recv().map_err(|_| {
                TodoError::new(
                    ErrorCode::VerifyNotRun,
                    "a verify run ended without a result",
                )
            })?;
            running -= 1;
            record(index, result?)?;
        }
        Ok(())
    })
}

/// Records the outcome of one group's run for every task of the group, as the one-task loop did
/// before (R-VERIFY-2, R-VERIFY-5, R-VERIFY-9): a pass writes `verified` (or makes a given-back task
/// done again), and a failure of `--wave` gives each task back. Adds the run to `runs` and, in text
/// mode, prints its line at once.
#[allow(clippy::too_many_arguments)]
fn record_group(
    ctx: &Context,
    out: &mut Output,
    found: &FoundTodo,
    cfg: &OpsConfig,
    quiet: &FoundTodo,
    retry: bool,
    group: &Group,
    outcome: CheckOutcome,
    seconds: f64,
    passed: &mut Vec<String>,
    failed: &mut Vec<(String, Failure)>,
    runs: &mut Vec<RunJson>,
) -> Result<()> {
    let ids = group.ids.join(", ");
    let (run_passed, line) = match outcome {
        CheckOutcome::Passed => {
            for id in &group.ids {
                let op = if retry {
                    TaskOp::VerifyRetryPassed {
                        command: &group.command,
                    }
                } else {
                    TaskOp::VerifyPassed {
                        command: &group.command,
                    }
                };
                edit_one_task(ctx, out, META.name, id, &op, cfg, Some(quiet.clone()))?;
                passed.push(id.clone());
            }
            (true, format!("{ids}: passed in {seconds:.1} s"))
        }
        CheckOutcome::Failed(failure) => {
            for id in &group.ids {
                if !retry {
                    let note_text = failure.note_text();
                    let op = TaskOp::VerifyWaveFailed {
                        command: &group.command,
                        last_line: &note_text,
                    };
                    edit_one_task(ctx, out, META.name, id, &op, cfg, Some(quiet.clone()))?;
                }
                let mut own = failure.clone();
                own.log = log_of(found, id)?;
                failed.push((id.clone(), own));
            }
            let line = if failure.timed_out {
                format!("{ids}: timed out after {} s", cfg.verify_timeout_seconds)
            } else {
                format!("{ids}: failed in {seconds:.1} s")
            };
            (false, line)
        }
        CheckOutcome::NotRun { reason } => return Err(verify::not_run_error(&ids, &reason)),
    };
    runs.push(RunJson {
        tasks: group.ids.clone(),
        command: group.command.clone(),
        passed: run_passed,
        seconds: (seconds * 10.0).round() / 10.0,
    });
    if !out.is_json() {
        out.write_line(&line);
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
        out.write_line(&format!(
            "dry run: would {verb} {} task(s): {}",
            ids.len(),
            ids.join(", ")
        ));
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
        return Err(TodoError::new(
            ErrorCode::Usage,
            "--note cannot be empty for --mark-verified",
        ));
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
        out.write_line(&format!(
            "marked {} task(s) as verified: {}",
            ids.len(),
            ids.join(", ")
        ));
    }
    Ok(())
}

/// The task's canonical ID and its `verify` command. A task without one has nothing to run.
fn read_verify_line(
    found: &FoundTodo,
    cfg: &OpsConfig,
    task_input: &str,
) -> Result<(String, String)> {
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
