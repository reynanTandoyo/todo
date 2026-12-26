//! `todo done T-012 T-013 --commit HEAD`: several tasks that share one commit are finished in one write
//! (R-SCOPE-9). The files of the commits are compared with the files of all the tasks together, each
//! task is checked as `done` checks one, each distinct verify command runs once before the write, and
//! either every task is finished or none is.

use std::path::Path;

use chrono::{DateTime, FixedOffset};
use serde::Serialize;

use crate::atomic::read_file_with_snapshot;
use crate::cli::done::{
    Args, META, PlannedCheck, plan_check, refuse_other_tasks_head, reuses_recorded_commits,
};
use crate::cli::{CheckState, Context, resolve_opt_text_arg, write_ready_lines};
use crate::doc::{Document, EntryKind, Task, TaskChangeIntent, TaskId};
use crate::error::{ErrorCode, Result, TodoError};
use crate::find::{FoundTodo, verify_folder};
use crate::ops::commit_files::{Uncommitted, resolve_commits, scope_of_commits, uncommitted_files};
use crate::ops::identity::done_by;
use crate::ops::read::{build_task_json, is_task_ready, waits_on_task};
use crate::ops::scope::{CommitScope, check_shared_commit, files_busy};
use crate::ops::verify::{self, CheckOutcome};
use crate::ops::{
    DocWritePlan, DoneCheck, NewlyReadyTask, OpEnv, OpsConfig, ReadyToClose, TaskJson, TaskOp,
    check_task_writable, edit_doc_with_found_and_state_and_write, file_label, parse_doc_for_write,
    resolve_task_in_doc,
};
use crate::output::Output;
use crate::state::StateDir;

/// Runs `todo done` for the several tasks that `args` names (R-SCOPE-9). `done::run` calls it when
/// there is more than one task.
pub(crate) fn run(args: &Args, ctx: &Context, out: &mut Output) -> Result<()> {
    if args.commit.is_empty() {
        return Err(TodoError::new(
            ErrorCode::Usage,
            "several tasks are finished in one done only with the commit they share: pass --commit",
        ));
    }

    // Resolve `--commit` before the write lock is taken (R-WRITE-4, NFR-5).
    let git_dir = ctx
        .file
        .as_deref()
        .and_then(Path::parent)
        .filter(|p| !p.as_os_str().is_empty());
    let (found, cfg) = ctx.load_config_with_found()?;
    let commits = resolve_commits(&args.commit, git_dir)?;
    let commit_text = commits.join(", ");
    // Who did the work (R-WRITE-16): the author of the first commit, left out when git can't say.
    let by = done_by(
        found.path.parent().filter(|p| !p.as_os_str().is_empty()),
        commits.first().map(String::as_str),
    );
    let resolved_note = resolve_opt_text_arg(args.note.as_deref())?;

    // The tasks as the file holds them now, each with its formatted ID, in the order given.
    let bytes = read_file_with_snapshot(&found.path)?.bytes;
    let doc = parse_doc_for_write(&bytes, &file_label(&found.path), &cfg)?;
    let named = named_tasks(&doc, &args.tasks, &cfg)?;
    let ids: Vec<String> = named.iter().map(|(_, id)| id.clone()).collect();

    // R-SCOPE-7: in a shared checkout HEAD may be the commit another worker has just made. The
    // refusal is given only when every task would be refused.
    let head_given = args
        .commit
        .iter()
        .any(|raw| raw.trim().eq_ignore_ascii_case("HEAD"));
    if head_given && !ctx.force {
        let refusals: Vec<TodoError> = args
            .tasks
            .iter()
            .filter_map(|input| refuse_other_tasks_head(&found, &cfg, input, git_dir).err())
            .collect();
        if refusals.len() == args.tasks.len()
            && let Some(first) = refusals.into_iter().next()
        {
            return Err(first);
        }
    }

    // Which files the commits changed (R-SCOPE-2, R-SCOPE-8), also asked of git before the lock. The
    // commits that every task already records are not checked again (R-WRITE-21).
    let reuses = named
        .iter()
        .all(|(task, _)| reuses_recorded_commits(&commits, &task.commit));
    let scope = if reuses {
        CommitScope::NoGit
    } else {
        scope_of_commits(&found.path, &cfg, &commits)?
    };
    let cwd = std::env::current_dir().unwrap_or_default();
    let folder = verify_folder(&found, &cwd);
    let before: Vec<Uncommitted> = uncommitted_files(&found.path, &folder, &cfg, &scope, &commits)?;

    // R-SCOPE-9: the files of the commits are compared with the `files` of all the tasks together,
    // before any command runs. The scope this returns is the one each task is checked with.
    let shared = check_shared_commit(&named, &scope, ctx.force)?;
    let plans: Vec<PlannedCheck> = args
        .tasks
        .iter()
        .map(|input| plan_check(ctx, &found, &cfg, args, input, &shared, &before))
        .collect::<Result<Vec<PlannedCheck>>>()?;

    // Each distinct verify command runs once, for every task that names it (R-SCOPE-9).
    let mut commands: Vec<(String, Vec<String>)> = Vec::new();
    for plan in &plans {
        if let PlannedCheck::Run { id, command } = plan {
            match commands.iter().position(|(text, _)| text == command) {
                Some(index) => commands[index].1.push(id.clone()),
                None => commands.push((command.clone(), vec![id.clone()])),
            }
        }
    }
    for (command, command_ids) in &commands {
        run_shared_check(&found, &cfg, command, command_ids, out)?;
    }
    // A command that ran may have changed files, so git is asked once more (R-SCOPE-3).
    let uncommitted: Vec<Uncommitted> = if commands.is_empty() {
        before
    } else {
        uncommitted_files(&found.path, &folder, &cfg, &scope, &commits)?
    };

    let checks: Vec<(DoneCheck<'_>, CheckState)> = plans
        .iter()
        .map(|plan| match plan {
            PlannedCheck::Recorded(check, state) => (*check, *state),
            PlannedCheck::Run { command, .. } => (
                DoneCheck::Passed {
                    command: command.as_str(),
                },
                CheckState::Passed,
            ),
        })
        .collect();
    let states: Vec<CheckState> = checks.iter().map(|(_, state)| *state).collect();
    let notes: Vec<String> = (0..ids.len())
        .map(|index| shared_note(resolved_note.as_deref(), &ids, index))
        .collect();

    // The write takes the lock once. Every task is checked again under it, and the edits of all of
    // them are written together, so that either all are finished or none is.
    let res = edit_doc_with_found_and_state_and_write(
        ctx,
        found.clone(),
        &cfg,
        META.name,
        out,
        |doc, archive, _state, label, agent, now| {
            let locked = named_tasks(doc, &args.tasks, &cfg)?;
            let scope_now = check_shared_commit(&locked, &scope, ctx.force)?;
            let env = OpEnv {
                cfg: &cfg,
                agent,
                force: ctx.force,
                now,
                session: ctx.session.as_deref(),
            };
            let task_ids: Vec<TaskId> = locked.iter().map(|(task, _)| task.id).collect();

            // Before the edits: the open tasks that wait on these and are not ready, and the milestones
            // above them that are ready to close (R-DEP-4, R-MILE-6). `edit_task_core` does the same for
            // one task.
            let pre_not_ready: Vec<TaskId> = doc
                .tasks
                .iter()
                .filter(|t| {
                    locked
                        .iter()
                        .any(|(finished, _)| waits_on_task(doc, t, finished))
                        && !is_task_ready(doc, t, archive, now, &cfg)
                })
                .map(|t| t.id)
                .collect();
            let pre_ready_to_close: Vec<TaskId> = locked
                .iter()
                .flat_map(|(task, _)| doc.ready_to_close_above(task))
                .map(|m| m.id)
                .collect();

            let mut edits = Vec::new();
            for (((task, _), (check, _)), note) in locked.iter().zip(&checks).zip(&notes) {
                check_task_writable(doc, task, label, archive)?;
                let op = TaskOp::Done {
                    note: Some(note.as_str()),
                    commit: Some(commit_text.as_str()),
                    by: by.as_deref(),
                    scope: &scope_now,
                    uncommitted: &uncommitted,
                    check: *check,
                    from_blocked: args.from_blocked,
                };
                edits.extend(op.build_edits(doc, task, &env)?);
            }
            edits.sort_by_key(|edit| edit.range.start);

            let intent = TaskChangeIntent {
                modified_ids: task_ids.iter().copied().collect(),
                ..TaskChangeIntent::default()
            };
            let archive_owned = archive.cloned();
            let cfg_owned = cfg.clone();
            Ok(DocWritePlan::Edits {
                edits,
                intent,
                build_value: Box::new(move |new_doc| {
                    shared_value(
                        new_doc,
                        archive_owned.as_ref(),
                        &task_ids,
                        &pre_not_ready,
                        &pre_ready_to_close,
                        now,
                        &cfg_owned,
                    )
                }),
            })
        },
    )?;

    let done = res.value;
    if out.is_json() {
        let json = SharedDoneJson {
            tasks: done
                .tasks
                .iter()
                .zip(&states)
                .map(|(task, state)| TaskDoneJson {
                    task,
                    check: state.word(),
                })
                .collect(),
            newly_ready: &done.newly_ready,
            ready_to_close: &done.ready_to_close,
        };
        out.emit_json_ok(META.name, &json);
        return Ok(());
    }
    for (task, state) in done.tasks.iter().zip(&states) {
        out.write_line(&format!("{}: {} ok", task.id, META.name));
        if let Some(line) = state.line() {
            out.write_line(line);
        }
        if let Some(accept) = &task.accept {
            out.write_line(&format!("accept: {accept}"));
        }
    }
    write_ready_lines(out, &done.newly_ready, &done.ready_to_close);
    Ok(())
}

/// The tasks that `inputs` names, each with its formatted ID, in the order given. A task named twice is
/// a usage error; an entry that is not a task (a milestone, a question, an idea) is refused, and is
/// finished alone (R-SCOPE-9).
fn named_tasks<'a>(
    doc: &'a Document,
    inputs: &[String],
    cfg: &OpsConfig,
) -> Result<Vec<(&'a Task, String)>> {
    let mut named: Vec<(&Task, String)> = Vec::with_capacity(inputs.len());
    for input in inputs {
        let task = resolve_task_in_doc(doc, input)?;
        let id = cfg.id_config.format_id(task.id);
        if named.iter().any(|(_, seen)| *seen == id) {
            return Err(
                TodoError::new(ErrorCode::Usage, format!("{id} is named twice")).with_task(id),
            );
        }
        let kind = task.kind();
        if kind != EntryKind::Task {
            return Err(TodoError::new(
                ErrorCode::BadValue,
                format!("{id} is a {}; finish it alone", kind.as_str()),
            )
            .with_task(id));
        }
        named.push((task, id));
    }
    Ok(named)
}

/// Runs one verify command of the shared finish (R-SCOPE-9). A pass returns `Ok`. A failure prints its
/// tail and is refused with `VERIFY_FAILED`; a check that could not run is refused with
/// `VERIFY_NOT_RUN`. Either way nothing is written, and the error names every task with this command.
fn run_shared_check(
    found: &FoundTodo,
    cfg: &OpsConfig,
    command: &str,
    ids: &[String],
    out: &mut Output,
) -> Result<()> {
    let Some(first) = ids.first() else {
        return Ok(());
    };
    let cwd = std::env::current_dir().unwrap_or_default();
    let folder = verify_folder(found, &cwd);
    let state = StateDir::from_found(found)?;
    let log = verify::log_path(state.path(), first);
    match verify::run_check(cfg, command, &folder, &log)? {
        CheckOutcome::Passed => Ok(()),
        CheckOutcome::NotRun { reason } => Err(verify::not_run_error(first, &reason)),
        CheckOutcome::Failed(failure) => {
            if !out.is_json() {
                for line in &failure.tail {
                    out.info(line);
                }
            }
            let message = format!(
                "verify of {} failed ({}), so nothing was written: {}",
                ids.join(", "),
                verify::exit_text(&failure),
                failure.last_line
            );
            Err(verify::failure_error(first, &failure, message))
        }
    }
}

/// The note of task `index` of a shared `done`: the note given, then `(commit shared with <the other
/// IDs>)`; without a note, `commit shared with <the other IDs>` (R-SCOPE-9).
fn shared_note(note: Option<&str>, ids: &[String], index: usize) -> String {
    let others: Vec<&str> = ids
        .iter()
        .enumerate()
        .filter(|(other, _)| *other != index)
        .map(|(_, id)| id.as_str())
        .collect();
    let others = others.join(", ");
    match note {
        Some(text) => format!("{text} (commit shared with {others})"),
        None => format!("commit shared with {others}"),
    }
}

/// What the write of a shared `done` returns: each task as it is now, and the tasks and milestones
/// that became ready (`R-DEP-4`, `R-MILE-6`), as `edit_task_core` gives them for one task.
struct SharedDone {
    tasks: Vec<TaskJson>,
    newly_ready: Vec<NewlyReadyTask>,
    ready_to_close: Vec<ReadyToClose>,
}

/// Builds [`SharedDone`] from the edited document. A dependent whose files another agent's live claim
/// holds is not newly ready (`R-DEP-4`, `R-SCOPE-1`); a milestone counts once, and only when it was not
/// ready to close before the write.
fn shared_value(
    doc: &Document,
    archive: Option<&Document>,
    ids: &[TaskId],
    pre_not_ready: &[TaskId],
    pre_ready_to_close: &[TaskId],
    now: DateTime<FixedOffset>,
    cfg: &OpsConfig,
) -> Result<SharedDone> {
    let mut finished: Vec<&Task> = Vec::with_capacity(ids.len());
    for id in ids {
        let task = doc.task_by_id(*id).ok_or_else(|| {
            TodoError::new(
                ErrorCode::WriteFailed,
                format!(
                    "edited task {} missing after verification",
                    cfg.id_config.format_id(*id)
                ),
            )
        })?;
        finished.push(task);
    }
    let tasks: Vec<TaskJson> = finished
        .iter()
        .map(|&task| build_task_json(doc, task, archive, false, now, cfg))
        .collect();
    let newly_ready: Vec<NewlyReadyTask> = pre_not_ready
        .iter()
        .filter_map(|id| {
            let task = doc.task_by_id(*id)?;
            let ready = is_task_ready(doc, task, archive, now, cfg)
                && files_busy(doc, task, task.owner.as_deref(), now, cfg).is_empty();
            ready.then(|| NewlyReadyTask {
                id: cfg.id_config.format_id(task.id),
                priority: task.priority.clone(),
                title: task.title.clone(),
            })
        })
        .collect();
    let mut ready_to_close: Vec<ReadyToClose> = Vec::new();
    let mut seen: Vec<TaskId> = Vec::new();
    for &task in &finished {
        for milestone in doc.ready_to_close_above(task) {
            if pre_ready_to_close.contains(&milestone.id) || seen.contains(&milestone.id) {
                continue;
            }
            seen.push(milestone.id);
            ready_to_close.push(ReadyToClose {
                id: cfg.id_config.format_id(milestone.id),
                title: milestone.title.clone(),
            });
        }
    }
    Ok(SharedDone {
        tasks,
        newly_ready,
        ready_to_close,
    })
}

/// One task of the shared JSON output: the task as it is now, with the value of its `check`.
#[derive(Serialize)]
struct TaskDoneJson<'a> {
    #[serde(flatten)]
    task: &'a TaskJson,
    check: &'static str,
}

/// The JSON data of a shared `done`: `tasks`, and `newly_ready` and `ready_to_close` when not empty.
#[derive(Serialize)]
struct SharedDoneJson<'a> {
    tasks: Vec<TaskDoneJson<'a>>,
    #[serde(skip_serializing_if = "<[NewlyReadyTask]>::is_empty")]
    newly_ready: &'a [NewlyReadyTask],
    #[serde(skip_serializing_if = "<[ReadyToClose]>::is_empty")]
    ready_to_close: &'a [ReadyToClose],
}
