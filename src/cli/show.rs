//! `todo show` command: display a single task block and its dependencies (T-021; R-READ-2, R-DEP-2).

use clap::Args as ClapArgs;
use serde::Serialize;

use crate::cli::{CommandKind, CommandMeta, Context, load_read, write_milestone_chain};
use crate::doc::{Document, Task};
use crate::error::{ErrorCode, Result, TodoError};
use crate::lock::current_time;
use crate::ops::{
    LoadedRead, OpsConfig, TaskJson, build_task_json, file_label, milestone_chain_json, questions_about,
    resolve_task_by_title,
};
use crate::output::Output;

/// Metadata for the `show` command.
pub const META: CommandMeta = CommandMeta {
    name: "show",
    summary: "Show full details of a task",
    kind: CommandKind::Read,
    details: "Prints the task block exactly as it appears in TODO.md (or TODO-archive.md if archived), then the questions about it with their status, then the milestones above it from the top down with their goals. With `--json`, returns all known and unknown fields, notes, line numbers, dependencies with their statuses, tasks waiting on this task, the questions about it (`questions`), the milestones above it (`milestones`), whether `next` could hand it out now (`ready`) and what the detail rule lacks at the target level (`missing`, R-DETAIL-2). Works for milestones too. Several IDs are read in one call: the text shows the blocks one after another, and `--json` returns `{\"tasks\": [...]}` with the same objects, in the order given; one unknown ID fails the whole call.",
    examples: &[
        "todo show T-001",
        "todo show 1",
        "todo show t-1 --json",
        "todo show T-001 T-002 T-003 --json",
    ],
};

/// Arguments for `todo show`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// Task IDs (e.g. `T-001`, `t1`, or `1`); several IDs are read in one call.
    #[arg(value_name = "TASK", required = true)]
    pub tasks: Vec<String>,
}

/// Where a task was found: its document, the other document, the task and whether it is archived.
type Found<'a> = (&'a Document, Option<&'a Document>, &'a Task, bool);

/// Looks up one task by ID or title, in `TODO.md` first and then in the archive.
fn find_task<'a>(
    cfg: &OpsConfig,
    loaded: &'a LoadedRead,
    input: &str,
    out: &mut Output,
) -> Result<Found<'a>> {
    if let Some(task_id) = cfg.id_config.parse_user_id(input) {
        let id_str = cfg.id_config.format_id(task_id);
        if let Some(t) = loaded.doc.task_by_id(task_id) {
            Ok((&loaded.doc, loaded.archive.as_ref(), t, false))
        } else if let Some(ref arch_doc) = loaded.archive
            && let Some(t) = arch_doc.task_by_id(task_id)
        {
            let arch_label = file_label(&cfg.archive_path(&loaded.found.path));
            for problem in &arch_doc.problems {
                out.warn(problem.format_with_path(&arch_label));
            }
            Ok((arch_doc, Some(&loaded.doc), t, true))
        } else {
            Err(
                TodoError::new(ErrorCode::NotFound, format!("task {id_str} not found"))
                    .with_task(id_str),
            )
        }
    } else {
        let t = resolve_task_by_title(&loaded.doc, input)?;
        Ok((&loaded.doc, loaded.archive.as_ref(), t, false))
    }
}

/// Runs `todo show <task>...`.
pub fn run(args: Args, ctx: &Context, out: &mut Output) -> Result<()> {
    let (cfg, loaded) = load_read(ctx, out, false, true)?;

    // Every task is found before anything is printed, so one unknown ID fails the whole call.
    let mut found: Vec<Found<'_>> = Vec::with_capacity(args.tasks.len());
    for input in &args.tasks {
        found.push(find_task(&cfg, &loaded, input, out)?);
    }

    if out.is_json() {
        let now = current_time();
        let mut jsons: Vec<_> = found
            .iter()
            .map(|&(primary, secondary, task, archived)| {
                build_task_json(primary, task, secondary, archived, now, &cfg)
            })
            .collect();
        if jsons.len() == 1 {
            out.emit_json_ok(META.name, &jsons.remove(0));
        } else {
            out.emit_json_ok(META.name, &ManyJson { tasks: jsons });
        }
        return Ok(());
    }

    for (index, &(primary_doc, secondary_doc, task, archived)) in found.iter().enumerate() {
        if index > 0 {
            out.write_line("");
        }
        write_task_text(out, &cfg, primary_doc, secondary_doc, task, archived);
    }
    Ok(())
}

/// `data` of `show --json` with several IDs: the objects of the single form, in the order given.
#[derive(Serialize)]
struct ManyJson {
    tasks: Vec<TaskJson>,
}

/// Prints one task block, the questions about it and the milestones above it.
fn write_task_text(
    out: &mut Output,
    cfg: &OpsConfig,
    primary_doc: &Document,
    secondary_doc: Option<&Document>,
    task: &Task,
    archived: bool,
) {
    for line in &primary_doc.line_doc.lines[task.block_range.clone()] {
        out.write_line(&line.text);
    }

    let questions = questions_about(primary_doc, secondary_doc, archived, task.id, cfg);
    if !questions.is_empty() {
        out.write_line("");
        out.write_line(&format!(
            "Questions about {}:",
            cfg.id_config.format_id(task.id)
        ));
        for question in &questions {
            let archived_note = if question.archived { " (archived)" } else { "" };
            out.write_line(&format!(
                "- {} · {} · {}{archived_note}",
                question.id, question.status, question.title
            ));
        }
    }

    let milestones = milestone_chain_json(primary_doc, task, cfg);
    if !milestones.is_empty() {
        out.write_line("");
        write_milestone_chain(out, &cfg.id_config.format_id(task.id), &milestones);
    }
}
