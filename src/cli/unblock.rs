//! `todo unblock` command: return a blocked task to claimed or open, or hand it to a named agent
//! (T-025, T-312; R-WRITE-5, R-WRITE-9, DEC-077).

use clap::Args as ClapArgs;

use crate::cli::{
    CommandKind, CommandMeta, Context, edit_one_task, report_task_ok, validate_agent_name,
};
use crate::error::{ErrorCode, Result, TodoError};
use crate::ops::TaskOp;
use crate::ops::task_ops::UnblockTarget;
use crate::output::Output;

/// Metadata for the `unblock` command.
pub const META: CommandMeta = CommandMeta {
    name: "unblock",
    summary: "Unblock a blocked task back to claimed or open, or hand it to a named agent",
    kind: CommandKind::Write,
    details: "Unblocks a `blocked` task and appends an `unblocked` note. Without a flag it returns to `claimed` (with a fresh `claimed` timestamp) if it has an `owner`, or to `open` otherwise. `--owner <NAME>` makes it `claimed` by NAME with a fresh claim time. The session follows the owner: the caller's session is written only when NAME is the caller, and an existing session stays only when NAME already owns the task; otherwise it is removed. `--open` makes it `open` and removes the owner and the claim. `--owner` and `--open` cannot be combined. A task that another agent owns still needs `--force`. The text output ends with a `status:` line that says which status was chosen and why.",
    examples: &[
        "todo unblock T-012 --agent agent-1",
        "todo unblock T-012 --agent agent-1 --note \"schema merged\"",
        "todo unblock T-012 --agent coordinator --owner worker-3 --note \"fixture fixed\"",
        "todo unblock T-012 --agent coordinator --force --open",
    ],
};

/// Arguments for `todo unblock`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// Task ID (e.g. `T-012`, `t12`, or `12`).
    #[arg(value_name = "TASK")]
    pub task: String,

    /// Optional note explaining why the task is unblocked.
    #[arg(long, value_name = "TEXT")]
    pub note: Option<String>,

    /// Unblock straight to claimed by this agent (for a task that stuck or a failed check gave back).
    #[arg(long, value_name = "NAME")]
    pub owner: Option<String>,

    /// Unblock to open and remove the owner and the claim.
    #[arg(long)]
    pub open: bool,
}

/// Runs `todo unblock <task>`.
pub fn run(args: Args, ctx: &Context, out: &mut Output) -> Result<()> {
    if args.owner.is_some() && args.open {
        return Err(TodoError::new(
            ErrorCode::Usage,
            "--owner and --open cannot be combined",
        ));
    }
    let note = args.note.as_deref();
    let op = match (args.owner.as_deref(), args.open) {
        (Some(name), _) => TaskOp::UnblockTo {
            note,
            to: UnblockTarget::Owner(validate_agent_name(name)?),
        },
        (None, true) => TaskOp::UnblockTo {
            note,
            to: UnblockTarget::Open,
        },
        (None, false) => TaskOp::Unblock { note },
    };
    let cfg = ctx.load_config()?;
    let res = edit_one_task(ctx, out, META.name, &args.task, &op, &cfg, None)?;
    report_task_ok(out, META.name, &res);
    if !out.is_json() {
        let line = match res.task.status.as_str() {
            "claimed" => format!(
                "status: claimed by {}",
                res.task.owner.as_deref().unwrap_or("\u{2014}")
            ),
            "open" if args.open => "status: open (--open)".to_string(),
            "open" => "status: open (it had no owner: stuck or a failed check gave it back; \
                       claim it again, or unblock with --owner <name>)"
                .to_string(),
            other => format!("status: {other}"),
        };
        out.write_line(&line);
    }
    Ok(())
}
