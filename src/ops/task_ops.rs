//! One implementation of every single-task edit, shared by the single commands and `todo apply`.
//!
//! [`TaskOp`] names the operation with its already-validated parameters; [`TaskOp::build_edits`]
//! turns it into whole-line [`LineEdit`]s for one task. `todo claim`, `todo done`, ... and the
//! matching `todo apply` operations all call it, so a rule such as the forced-note audit line
//! exists once. Argument parsing, empty-text checks and output stay with the callers.

use chrono::{DateTime, FixedOffset};
use serde::Deserialize;

use crate::doc::{
    COMBINED_PART_SEPARATOR, Document, EntryKind, LineEdit, Status, Task, agent_names_equal,
};
use crate::error::{ErrorCode, Result, TodoError};
use crate::ops::commit_files::Uncommitted;
use crate::ops::milestone;
use crate::ops::pipeline::{build_claim_edits_with_note, build_release_edits};
use crate::ops::rules::{
    OwnershipDecision, StatusCommand, TaskCommand, check_ownership, check_promotable,
    forced_note_text, plan_claim, plan_release, validate_done_from_blocked, validate_transition,
};
use crate::ops::scope::{CommitScope, check_claim_files, check_done_commit, check_done_committed};
use crate::ops::verify::failed_checks_since_restart;
use crate::ops::{OpsConfig, TaskEditBuilder};

/// Who performs an operation, when, and with which settings.
#[derive(Clone, Copy)]
pub struct OpEnv<'a> {
    /// Settings loaded from `todo.toml`.
    pub cfg: &'a OpsConfig,
    /// Agent performing the change.
    pub agent: &'a str,
    /// Whether `--force` was given.
    pub force: bool,
    /// Time used for notes and claim timestamps.
    pub now: DateTime<FixedOffset>,
    /// Agent session written on new claims (`R-CLAIM-7`), if known.
    pub session: Option<&'a str>,
}

/// One change to apply with `set` (applied in the order given).
#[derive(Debug, Clone, Copy)]
pub enum SetChange<'a> {
    /// Replace the title.
    Title(&'a str),
    /// Set a field.
    Field(&'a str, &'a str),
    /// Remove a field.
    Unset(&'a str),
    /// Add a note in the same write (from v1.9: set --add-files, R-SCOPE-6).
    Note(&'a str),
}

/// What `done` did about the task's `verify` command (`R-VERIFY-1`), recorded with the done change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DoneCheck<'a> {
    /// No check ran and none is recorded: the task has no `verify` line, `verify = false`, or
    /// `verify_when = "wave"`.
    NotChecked,
    /// `done --no-verify --force`: the check was skipped; the note `forced done without verify`
    /// says so.
    Skipped,
    /// `done --defer-verify`: the command is left for `todo verify --wave`; the note
    /// `verify deferred` says so, and the task gets no `verified` line.
    Deferred,
    /// The `verify` line is a hand check (`R-VERIFY-7`): nothing ran; the note `manual check,
    /// confirmed by <agent>` says so, and the task gets no `verified` line.
    Manual,
    /// The command passed; the task gets `verified` with today's date.
    Passed {
        /// The command that passed. It must still be the task's `verify` line when the change is
        /// written, so the pass is for the command that is recorded.
        command: &'a str,
    },
}

/// Where `unblock --open` or `unblock --owner` puts a blocked task (R-WRITE-5, DEC-077).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnblockTarget<'a> {
    /// `unblock --open`: open, owner and claim removed.
    Open,
    /// `unblock --owner <NAME>`: claimed by NAME with a fresh claim time (R-WRITE-5).
    Owner(&'a str),
}

/// A single-task edit with its parameters (text already resolved and checked by the caller).
#[derive(Debug, Clone, Copy)]
pub enum TaskOp<'a> {
    /// Claim the task (`R-WRITE-2`).
    Claim,
    /// Release the claim.
    Release,
    /// Mark done, optionally with a note and a `commit` field.
    Done {
        /// Optional note text.
        note: Option<&'a str>,
        /// Optional commit value for the `commit` field.
        commit: Option<&'a str>,
        /// Optional `by` value: the person behind the work (`R-WRITE-16`).
        by: Option<&'a str>,
        /// What git said about the commit before the lock (`R-SCOPE-2`), checked against the task's
        /// `files`.
        scope: &'a CommitScope,
        /// The files of the folder that the commit does not hold, asked of git before the lock
        /// (`R-SCOPE-3`); checked against the task's `files` when the change is written.
        uncommitted: &'a [Uncommitted],
        /// What the check did, recorded with the change (`R-VERIFY-1`).
        check: DoneCheck<'a>,
        /// `done --from-blocked` (`R-WRITE-22`): the task is `blocked` and is closed in one step;
        /// the note `unblocked — closed from blocked: <reason>` comes before the `done` note.
        from_blocked: bool,
    },
    /// `done` whose `verify` command failed (`R-VERIFY-1`): the task stays claimed, `attempts` is
    /// raised by one and the note `verify failed — <last line>` is added. When this failure is the
    /// `verify_attempts`-th since the task last went back to work, the task is given back as `stuck`
    /// does, with the note `stuck — verify failed <N> times: <last line>`.
    VerifyFailed {
        /// The command that failed; it must still be the task's `verify` line.
        command: &'a str,
        /// The last line of its output.
        last_line: &'a str,
    },
    /// `verify --wave` on a done task whose command passed (`R-VERIFY-2`): writes `verified`.
    VerifyPassed {
        /// The command that passed; it must still be the task's `verify` line.
        command: &'a str,
    },
    /// `verify --mark-verified` on a done task (`R-VERIFY-6`): writes `verified` and the note
    /// `verified — marked without running: <note>`; no command runs.
    VerifyMarked {
        /// Why the check is taken as made, from `--note`.
        note: &'a str,
    },
    /// `verify --retry-given-back` on a task that a failed check gave back and whose command now
    /// passed (`R-VERIFY-5`): the task is done again with the commit it already has, owned by the
    /// calling agent, with `verified` and the note `done — verify passed again after give-back`.
    VerifyRetryPassed {
        /// The command that passed; it must still be the task's `verify` line.
        command: &'a str,
    },
    /// `verify --wave` on a done task whose command failed (`R-VERIFY-2`): the task is reopened and
    /// given back as `stuck` does, with the note `stuck — verify failed after done: <last line>`.
    VerifyWaveFailed {
        /// The command that failed; it must still be the task's `verify` line.
        command: &'a str,
        /// The last line of its output.
        last_line: &'a str,
    },
    /// Drop the task with a reason. A milestone with unfinished entries below it is refused
    /// (R-MILE-2); `drop --tree` drops those entries first.
    Drop {
        /// Reason text.
        reason: &'a str,
    },
    /// Drop a milestone as part of `drop --tree` (R-MILE-2): as [`TaskOp::Drop`], without the
    /// check for unfinished entries below it.
    DropTree {
        /// Reason text.
        reason: &'a str,
    },
    /// Drop an entry below `milestone` as part of `drop --tree`; the note names the milestone.
    DropWithin {
        /// Canonical ID of the milestone being dropped.
        milestone: &'a str,
        /// Reason text.
        reason: &'a str,
    },
    /// Block the task with a reason.
    Block {
        /// Reason text.
        reason: &'a str,
    },
    /// block --release (R-WRITE-5): block, and give the claim back in the same write as release does,
    /// so the task holds no files (R-SCOPE-1).
    BlockRelease {
        /// Reason text.
        reason: &'a str,
    },
    /// Unblock the task, optionally with a note.
    Unblock {
        /// Optional note text.
        note: Option<&'a str>,
    },
    /// unblock --open or --owner (R-WRITE-5).
    UnblockTo {
        /// Optional note text.
        note: Option<&'a str>,
        /// Where the task goes: open, or claimed by a named agent.
        to: UnblockTarget<'a>,
    },
    /// Give a claimed task back to the planner with the problem (`R-STUCK-1`): blocked, no owner
    /// and no claim, one more `attempts`, the note `stuck — <problem>`.
    Stuck {
        /// The problem text, required and non-empty.
        reason: &'a str,
    },
    /// Reopen a done or dropped task, optionally with a note.
    Reopen {
        /// Optional note text.
        note: Option<&'a str>,
    },
    /// Answer a question task (marks it done). The note reads `answer — <text>` (format.md §9).
    Answer {
        /// Answer text.
        text: &'a str,
    },
    /// Turn an idea into a task (`R-KIND-1`): removes `type: idea`, sets the priority and, when
    /// given, the milestone and the level, and adds the note `promoted from idea`. The milestone is
    /// an ID the caller has already checked.
    Promote {
        /// Configured priority, canonical spelling.
        priority: &'a str,
        /// Canonical ID of the parent milestone, if any.
        milestone: Option<&'a str>,
        /// Configured level, canonical spelling, when the promotion sets one (`R-LEVEL-1`).
        difficulty: Option<&'a str>,
    },
    /// Append a note.
    Note {
        /// Note text.
        text: &'a str,
    },
    /// Change title and fields.
    Set {
        /// Changes in order.
        changes: &'a [SetChange<'a>],
    },
}

/// `verb`, or `verb — text` for a non-empty trimmed `text`.
fn note_with(verb: &str, text: Option<&str>) -> String {
    match text.map(str::trim).filter(|s| !s.is_empty()) {
        Some(t) => format!("{verb} \u{2014} {t}"),
        None => verb.to_string(),
    }
}

/// The `attempts` value after one more failure (`R-STUCK-1`): 1 when the task has no `attempts`
/// line yet, else the number written plus one. A value that is not a whole number is refused
/// (`BAD_VALUE`) rather than reset, so no failure count is lost silently.
fn attempts_after_failure(task: &Task, id_str: &str) -> Result<u64> {
    let Some(raw) = task.field_value("attempts") else {
        return Ok(1);
    };
    raw.trim()
        .parse::<u64>()
        .ok()
        .and_then(|n| n.checked_add(1))
        .ok_or_else(|| {
            TodoError::new(
                ErrorCode::BadValue,
                format!(
                    "attempts of {id_str} is not a whole number ({raw}); fix it by hand before giving the task back"
                ),
            )
            .with_task(id_str)
        })
}

/// Refuses a `set` that writes `final` (`R-LEVEL-3`, `BAD_VALUE`; the file stays as it was). The
/// reason must not be empty, the entry must be a task, and the task must stay above the target level
/// once the `difficulty` changes of the same `set` are made. `--unset final` is never refused.
fn check_final_changes(
    task: &Task,
    changes: &[SetChange<'_>],
    cfg: &OpsConfig,
    id_str: &str,
) -> Result<()> {
    let target = cfg.target_difficulty();
    let refuse = |message: String| TodoError::new(ErrorCode::BadValue, message).with_task(id_str);
    let mut difficulty = task.difficulty.clone();
    for change in changes {
        match *change {
            SetChange::Field(key, value) if key.trim().eq_ignore_ascii_case("difficulty") => {
                difficulty = Some(cfg.canonical_difficulty(value)?);
            }
            SetChange::Unset(key) if key.trim().eq_ignore_ascii_case("difficulty") => {
                difficulty = None;
            }
            SetChange::Field(key, value) if key.trim().eq_ignore_ascii_case("final") => {
                if value.trim().is_empty() {
                    return Err(refuse(format!(
                        "final needs a reason: say why {id_str} stays above the target level {target}"
                    )));
                }
                if task.kind() != EntryKind::Task {
                    return Err(refuse(format!(
                        "final applies only to a task; {id_str} is an entry of kind {}",
                        task.kind().as_str()
                    )));
                }
                if !cfg.is_above_target(difficulty.as_deref()) {
                    let message = if cfg.is_at_or_below_target(difficulty.as_deref()) {
                        format!(
                            "{id_str} is at the target level {target}; final keeps a task above it, so split the task instead"
                        )
                    } else {
                        format!(
                            "{id_str} has no configured level above the target {target}; give it a higher level first, or split the task instead"
                        )
                    };
                    return Err(refuse(message));
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// Refuses `verified` written from a check of a command that is no longer the task's `verify` line
/// (`R-VERIFY-1`): the check ran on the old command, so the write must not go through.
fn check_verify_command_unchanged(task: &Task, command: &str, id_str: &str) -> Result<()> {
    if task.verify.as_deref() == Some(command) {
        return Ok(());
    }
    Err(TodoError::new(
        ErrorCode::ChangedDuringWrite,
        format!("the verify line of {id_str} changed while its check ran; run the check again"),
    )
    .with_task(id_str))
}

/// Refuses a `verify --wave` write on a task that is no longer done (`R-VERIFY-2`).
fn require_done(task: &Task, id_str: &str) -> Result<()> {
    if task.status == Status::Done {
        return Ok(());
    }
    Err(TodoError::new(
        ErrorCode::BadTransition,
        format!(
            "{id_str} is {}, not done; only done tasks are checked by verify --wave",
            task.status.as_str()
        ),
    )
    .with_task(id_str))
}

/// Refuses `set` changes to the fields that only the check commands write (`R-WRITE-8`).
fn refuse_counted_fields(changes: &[SetChange<'_>], id_str: &str) -> Result<()> {
    for change in changes {
        let key = match *change {
            SetChange::Field(key, _) | SetChange::Unset(key) => key,
            SetChange::Title(_) | SetChange::Note(_) => continue,
        };
        let key = key.trim();
        if key.eq_ignore_ascii_case("attempts") || key.eq_ignore_ascii_case("verified") {
            return Err(TodoError::new(
                ErrorCode::BadValue,
                format!(
                    "cannot change `{key}` with set; it changes only through stuck, done, verify and reopen"
                ),
            )
            .with_task(id_str));
        }
    }
    Ok(())
}

impl TaskOp<'_> {
    /// Command name, used for forced notes and as the `apply` operation name.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Claim => "claim",
            Self::Release => "release",
            Self::Done { .. } | Self::VerifyFailed { .. } => "done",
            Self::VerifyPassed { .. }
            | Self::VerifyRetryPassed { .. }
            | Self::VerifyMarked { .. }
            | Self::VerifyWaveFailed { .. } => "verify",
            Self::Drop { .. } | Self::DropTree { .. } | Self::DropWithin { .. } => "drop",
            Self::Block { .. } | Self::BlockRelease { .. } => "block",
            Self::Unblock { .. } | Self::UnblockTo { .. } => "unblock",
            Self::Stuck { .. } => "stuck",
            Self::Reopen { .. } => "reopen",
            Self::Answer { .. } => "answer",
            Self::Promote { .. } => "promote",
            Self::Note { .. } => "note",
            Self::Set { .. } => "set",
        }
    }

    /// Builds the line edits for `task` (empty when nothing changes).
    pub fn build_edits(
        &self,
        doc: &Document,
        task: &Task,
        env: &OpEnv<'_>,
    ) -> Result<Vec<LineEdit>> {
        let (cfg, agent, now) = (env.cfg, env.agent, env.now);
        match self {
            Self::Claim => {
                let plan = plan_claim(task, agent, env.force, now, cfg)?;
                let files_note = check_claim_files(doc, task, agent, env.force, now, cfg)?;
                let (edits, _) = build_claim_edits_with_note(
                    doc,
                    task,
                    &plan,
                    env.session,
                    now,
                    files_note.as_deref(),
                );
                return Ok(edits);
            }
            Self::Release => {
                let plan = plan_release(task, agent, env.force, cfg)?;
                return Ok(build_release_edits(doc, task, &plan, agent, now).0);
            }
            Self::VerifyFailed { .. }
            | Self::VerifyPassed { .. }
            | Self::VerifyRetryPassed { .. }
            | Self::VerifyMarked { .. }
            | Self::VerifyWaveFailed { .. } => {
                return self.build_verify_edits(doc, task, env);
            }
            _ => {}
        }

        let id_str = cfg.id_config.format_id(task.id);
        let date = OpsConfig::format_note_date(now);
        let mut builder = TaskEditBuilder::new(doc, task);

        // R-MILE-2: a milestone is done or dropped only when nothing below it is unfinished.
        let mut forced_below: Option<usize> = None;
        if task.is_milestone() {
            let unfinished = doc.unfinished_below(task.id);
            if !unfinished.is_empty() {
                match self {
                    Self::Done { .. } if env.force => forced_below = Some(unfinished.len()),
                    Self::Done { .. } => {
                        return Err(milestone::refuse_unfinished(
                            cfg,
                            task,
                            &unfinished,
                            "finish them first, or pass --force to mark the milestone done anyway",
                        ));
                    }
                    Self::Drop { .. } => {
                        return Err(milestone::refuse_unfinished(
                            cfg,
                            task,
                            &unfinished,
                            &format!(
                                "use `todo drop {id_str} --tree --note <TEXT>` to drop them with it"
                            ),
                        ));
                    }
                    _ => {}
                }
            }
        }

        let ownership = match self {
            Self::Note { .. } => {
                check_ownership(task, TaskCommand::Note, agent, env.force, &id_str)?
            }
            Self::Set { .. } => check_ownership(task, TaskCommand::Set, agent, env.force, &id_str)?,
            Self::Promote { .. } => {
                check_promotable(task, &id_str)?;
                check_ownership(task, TaskCommand::Promote, agent, env.force, &id_str)?
            }
            _ => {
                let cmd = match self {
                    Self::Done { .. } | Self::Answer { .. } => StatusCommand::Done,
                    Self::Drop { .. } | Self::DropTree { .. } | Self::DropWithin { .. } => {
                        StatusCommand::Drop
                    }
                    Self::Block { .. } | Self::BlockRelease { .. } => StatusCommand::Block,
                    Self::Unblock { .. } | Self::UnblockTo { .. } => StatusCommand::Unblock,
                    Self::Stuck { .. } => StatusCommand::Stuck,
                    _ => StatusCommand::Reopen,
                };
                let (next, ownership) = if matches!(
                    self,
                    Self::Done {
                        from_blocked: true,
                        ..
                    }
                ) {
                    validate_done_from_blocked(task, agent, env.force, &id_str)?
                } else {
                    validate_transition(task, cmd, agent, env.force, &id_str)?
                };
                // unblock --open and --owner name their status; the transition check above still
                // requires a blocked task and the caller's right to change it.
                let next = match self {
                    Self::UnblockTo {
                        to: UnblockTarget::Open,
                        ..
                    } => Status::Open,
                    Self::UnblockTo {
                        to: UnblockTarget::Owner(_),
                        ..
                    } => Status::Claimed,
                    _ => next,
                };
                builder.set_status(next);
                match self {
                    Self::Done { .. } | Self::Answer { .. } => {
                        builder.set_owner(Some(agent));
                        builder.remove_claimed();
                    }
                    Self::Drop { .. } | Self::DropTree { .. } | Self::DropWithin { .. } => {
                        builder.remove_claimed();
                    }
                    Self::UnblockTo {
                        to: UnblockTarget::Owner(name),
                        ..
                    } => {
                        // R-WRITE-5, DEC-077: claimed by `name` with a fresh claim time. The session
                        // follows the owner: the caller's session only when `name` is the caller, the
                        // session of an earlier claim only when `name` already owns the task.
                        builder.set_owner(Some(name));
                        builder.set_claimed(&OpsConfig::format_claimed_timestamp(now));
                        if agent_names_equal(name, agent) {
                            builder.set_session(env.session);
                        } else if !task
                            .owner
                            .as_deref()
                            .is_some_and(|owner| agent_names_equal(owner, name))
                        {
                            builder.set_session(None);
                        }
                    }
                    Self::UnblockTo {
                        to: UnblockTarget::Open,
                        ..
                    } => {
                        builder.clear_owner_if_present();
                        builder.remove_claimed();
                    }
                    Self::Unblock { .. } if next == Status::Claimed => {
                        // The session of the claim is written only for the owner's own unblock, so an
                        // orchestrator that unblocks a worker's task leaves the worker's session alone.
                        builder.set_claimed(&OpsConfig::format_claimed_timestamp(now));
                        if task
                            .owner
                            .as_deref()
                            .is_some_and(|owner| agent_names_equal(owner, agent))
                        {
                            builder.set_session(env.session);
                        }
                    }
                    Self::Unblock { .. } => builder.remove_claimed(),
                    Self::BlockRelease { .. } => {
                        // R-SCOPE-1: the owner and the claim (with its session) go in this write.
                        builder.clear_owner_if_present();
                        builder.remove_claimed();
                    }
                    Self::Stuck { .. } => {
                        // R-STUCK-1: the owner and the claim (with its session) go; the level stays.
                        builder.clear_owner_if_present();
                        builder.remove_claimed();
                        let attempts = attempts_after_failure(task, &id_str)?;
                        builder.set_field("attempts", &attempts.to_string());
                    }
                    Self::Reopen { .. } => {
                        builder.set_owner(None);
                        builder.remove_claimed();
                        builder.unset_field("by");
                        // R-VERIFY-1: a reopened task has not passed its check any more.
                        builder.unset_field("verified");
                    }
                    _ => {}
                }
                ownership
            }
        };

        // R-SCOPE-2: the commit stays inside the task's files, and a task at the target level names
        // its commit. Checked after the status change is accepted, so a wrong status is reported first.
        let forced_scope = match self {
            Self::Done { scope, .. } => check_done_commit(task, cfg, scope, env.force, &id_str)?,
            _ => None,
        };
        // R-SCOPE-3: the commit holds the task's files as they are on disk.
        let forced_uncommitted = match self {
            Self::Done { uncommitted, .. } => {
                check_done_committed(task, uncommitted, env.force, &id_str)?
            }
            _ => None,
        };

        if let Self::Done {
            commit, by, check, ..
        } = self
        {
            if let Some(c) = commit {
                builder.set_field("commit", c);
            }
            if let Some(b) = by {
                builder.set_field("by", b);
            }
            if let DoneCheck::Passed { command } = check {
                check_verify_command_unchanged(task, command, &id_str)?;
                builder.set_field("verified", &date);
            }
        }
        if let Self::Promote {
            priority,
            milestone,
            difficulty,
        } = self
        {
            builder.unset_field("type");
            builder.set_field("priority", priority);
            if let Some(m) = milestone {
                builder.set_field("milestone", m);
            }
            if let Some(d) = difficulty {
                builder.set_field("difficulty", d);
            }
        }
        if let Self::Set { changes } = self {
            refuse_counted_fields(changes, &id_str)?;
            milestone::check_set_changes(doc, cfg, task, changes)?;
            check_final_changes(task, changes, cfg, &id_str)?;
            for change in *changes {
                match *change {
                    SetChange::Title(t) => builder.set_title(t),
                    SetChange::Field(k, v) if k.trim().eq_ignore_ascii_case("milestone") => {
                        builder.set_field(k, &milestone::canonical_parent(doc, cfg, v));
                    }
                    SetChange::Field(k, v) if k.trim().eq_ignore_ascii_case("priority") => {
                        // Only a configured priority is written, in its configured spelling (T-179).
                        let canonical = cfg.canonical_priority(v)?;
                        builder.set_field("priority", &canonical);
                    }
                    SetChange::Field("difficulty", v) => {
                        // Only configured difficulties are written (`R-WRITE-18`).
                        let canonical = cfg.canonical_difficulty(v)?;
                        builder.set_field("difficulty", &canonical);
                    }
                    SetChange::Field(k, v) => builder.set_field(k, v),
                    SetChange::Unset(k) => builder.unset_field(k),
                    SetChange::Note(text) => builder.add_note(&date, agent, text),
                }
            }
        }

        if let OwnershipDecision::Forced { previous_owner } = ownership {
            builder.add_note(
                &date,
                agent,
                &forced_note_text(self.name(), &previous_owner),
            );
        }
        if let Some(count) = forced_below {
            builder.add_note(
                &date,
                agent,
                &format!("forced done ({count} entries below unfinished)"),
            );
        }
        if let Some(text) = &forced_scope {
            builder.add_note(&date, agent, text);
        }
        if let Some(text) = &forced_uncommitted {
            builder.add_note(&date, agent, text);
        }
        if let Self::Done {
            check: DoneCheck::Skipped,
            ..
        } = self
        {
            builder.add_note(&date, agent, "forced done without verify");
        }
        if let Self::Done {
            check: DoneCheck::Deferred,
            ..
        } = self
        {
            builder.add_note(&date, agent, "verify deferred");
        }
        if let Self::Done {
            from_blocked: true, ..
        } = self
        {
            builder.add_note(
                &date,
                agent,
                &note_with(
                    "unblocked",
                    Some(&format!(
                        "closed from blocked: {}",
                        task.blocked_reason().unwrap_or(crate::doc::NO_REASON)
                    )),
                ),
            );
        }
        if let Self::Done {
            check: DoneCheck::Manual,
            ..
        } = self
        {
            builder.add_note(&date, agent, &format!("manual check, confirmed by {agent}"));
        }
        let note = match *self {
            Self::Done { note, .. } => Some(note_with("done", note)),
            Self::Drop { reason } | Self::DropTree { reason } => {
                Some(note_with("dropped", Some(reason)))
            }
            Self::DropWithin { milestone, reason } => {
                Some(format!("dropped with {milestone} \u{2014} {reason}"))
            }
            Self::Block { reason } | Self::BlockRelease { reason } => {
                Some(note_with("blocked", Some(reason)))
            }
            Self::Unblock { note } | Self::UnblockTo { note, .. } => {
                Some(note_with("unblocked", note))
            }
            Self::Stuck { reason } => Some(note_with("stuck", Some(reason))),
            Self::Reopen { note } => Some(note_with("reopened", note)),
            Self::Answer { text } => Some(note_with("answer", Some(text))),
            Self::Promote { .. } => Some("promoted from idea".to_string()),
            Self::Note { text } => Some(text.to_string()),
            _ => None,
        };
        if let Some(text) = note {
            builder.add_note(&date, agent, &text);
        }
        Ok(builder.build().0)
    }

    /// The edits of the three operations that record a check's result (`R-VERIFY-1`, `R-VERIFY-2`).
    fn build_verify_edits(
        &self,
        doc: &Document,
        task: &Task,
        env: &OpEnv<'_>,
    ) -> Result<Vec<LineEdit>> {
        let (cfg, agent, now) = (env.cfg, env.agent, env.now);
        let id_str = cfg.id_config.format_id(task.id);
        let date = OpsConfig::format_note_date(now);
        let mut builder = TaskEditBuilder::new(doc, task);
        match *self {
            Self::VerifyFailed { command, last_line } => {
                // `done` ran the check while the task was claimed: the change must still be for
                // that claim and that command (R-WRITE-9, R-CLAIM-3).
                check_verify_command_unchanged(task, command, &id_str)?;
                let (_, ownership) =
                    validate_transition(task, StatusCommand::Done, agent, env.force, &id_str)?;
                let attempts = attempts_after_failure(task, &id_str)?;
                builder.set_field("attempts", &attempts.to_string());
                if let OwnershipDecision::Forced { previous_owner } = ownership {
                    builder.add_note(
                        &date,
                        agent,
                        &forced_note_text(self.name(), &previous_owner),
                    );
                }
                let failures = failed_checks_since_restart(task).saturating_add(1);
                if failures >= cfg.verify_attempts {
                    // R-VERIFY-1: the task is given back as `stuck` does, with the count.
                    builder.clear_owner_if_present();
                    builder.remove_claimed();
                    builder.set_status(Status::Blocked);
                    let text =
                        format!("stuck \u{2014} verify failed {failures} times: {last_line}");
                    builder.add_note(&date, agent, &text);
                } else {
                    builder.add_note(&date, agent, &note_with("verify failed", Some(last_line)));
                }
            }
            Self::VerifyPassed { command } => {
                check_verify_command_unchanged(task, command, &id_str)?;
                require_done(task, &id_str)?;
                builder.set_field("verified", &date);
            }
            Self::VerifyMarked { note } => {
                require_done(task, &id_str)?;
                builder.set_field("verified", &date);
                builder.add_note(
                    &date,
                    agent,
                    &note_with("verified", Some(&format!("marked without running: {note}"))),
                );
            }
            Self::VerifyRetryPassed { command } => {
                check_verify_command_unchanged(task, command, &id_str)?;
                if !task.is_given_back_by_verify() {
                    return Err(TodoError::new(
                        ErrorCode::BadTransition,
                        format!(
                            "{id_str} was not given back by a failed check, so it is not retried"
                        ),
                    )
                    .with_task(id_str));
                }
                builder.set_status(Status::Done);
                builder.set_owner(Some(agent));
                builder.remove_claimed();
                builder.set_field("verified", &date);
                builder.add_note(
                    &date,
                    agent,
                    &note_with("done", Some("verify passed again after give-back")),
                );
            }
            Self::VerifyWaveFailed { command, last_line } => {
                // R-VERIFY-2: a failed check after done reopens the task and gives it back.
                check_verify_command_unchanged(task, command, &id_str)?;
                require_done(task, &id_str)?;
                let attempts = attempts_after_failure(task, &id_str)?;
                builder.set_field("attempts", &attempts.to_string());
                builder.set_status(Status::Blocked);
                builder.clear_owner_if_present();
                builder.remove_claimed();
                builder.unset_field("verified");
                builder.unset_field("by");
                let text = format!("verify failed after done: {last_line}");
                builder.add_note(&date, agent, &note_with("stuck", Some(&text)));
            }
            _ => {}
        }
        Ok(builder.build().0)
    }
}

/// Highest task number in `doc`, the archive and the ID state (`R-ID-2`); the next ID is one more.
#[must_use]
pub fn highest_task_number(doc: &Document, archive: Option<&Document>, state_highest: u64) -> u64 {
    let max_of = |d: &Document| d.tasks.iter().map(|t| t.id.number()).max().unwrap_or(0);
    max_of(doc)
        .max(archive.map_or(0, max_of))
        .max(state_highest)
}

/// The steps of a task given as text: each line is one step, and blank lines are skipped. A number
/// such as `1.` or `2)` at the start of a line is removed, because todo numbers the steps itself
/// (`R-DETAIL-1`). A dot not followed by a space or the end of the line stays (`2.5 GB`).
#[must_use]
pub fn steps_from_text(text: &str) -> Vec<String> {
    text.split(['\r', '\n'])
        .map(|line| strip_step_number(line.trim()).trim().to_string())
        .filter(|step| !step.is_empty())
        .collect()
}

/// `line` without a leading `1.` or `2)` and the spaces after it (see [`steps_from_text`]).
fn strip_step_number(line: &str) -> &str {
    let digits = line.bytes().take_while(u8::is_ascii_digit).count();
    if digits == 0 {
        return line;
    }
    let after = &line[digits..];
    let Some(rest) = after.strip_prefix(['.', ')']) else {
        return line;
    };
    if rest.is_empty() || rest.starts_with(' ') || rest.starts_with('\t') {
        rest
    } else {
        line
    }
}

/// The `steps` value of a JSON operation: a list of strings, or one string with line breaks
/// (`R-DETAIL-1`).
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub enum StepsInput {
    /// One string; each of its lines is a step.
    One(String),
    /// A list; each entry is a step, or several lines of them.
    Many(Vec<String>),
}

impl StepsInput {
    /// The steps as text with one step per line, for [`steps_from_text`].
    #[must_use]
    pub fn text(&self) -> String {
        match self {
            Self::One(text) => text.clone(),
            Self::Many(items) => items.join("\n"),
        }
    }
}

/// The lines of a new entry for its priority and the fields that may share the priority line, given in
/// the order of `docs/format.md` §10. Only a line that starts with `priority:` is split at the part
/// separator when it is read (§8), so a field gets a line of its own when there is no priority, or when
/// its value holds the separator.
#[must_use]
pub fn priority_lines(priority: Option<&str>, fields: &[(&str, Option<&str>)]) -> Vec<String> {
    let mut combined: Vec<String> = priority
        .map(|p| format!("- priority: {p}"))
        .into_iter()
        .collect();
    let mut own_lines = Vec::new();
    for (key, value) in fields {
        let Some(value) = value else { continue };
        if priority.is_none() || value.contains(COMBINED_PART_SEPARATOR) {
            own_lines.push(format!("- {key}: {value}"));
        } else {
            combined.push(format!("{key}: {value}"));
        }
    }
    let mut lines = Vec::new();
    if !combined.is_empty() {
        lines.push(combined.join(COMBINED_PART_SEPARATOR));
    }
    lines.extend(own_lines);
    lines
}

/// The values of a new task, already validated and trimmed (`todo add`, `add --from`, `apply`).
#[derive(Debug, Default)]
pub struct NewTask<'a> {
    /// Title text.
    pub title: &'a str,
    /// `priority` value.
    pub priority: Option<&'a str>,
    /// `difficulty` value (one of the configured difficulties; `R-WRITE-18`).
    pub difficulty: Option<&'a str>,
    /// `type` value.
    pub task_type: Option<&'a str>,
    /// `area` value.
    pub area: Option<&'a str>,
    /// `milestone` value: the canonical ID of the parent milestone (R-MILE-1).
    pub milestone: Option<&'a str>,
    /// `goal` value, for a milestone (R-MILE-1).
    pub goal: Option<&'a str>,
    /// `why` value: what the task is for.
    pub why: Option<&'a str>,
    /// `summary` value: what the entry is about, written for people (R-WRITE-19).
    pub summary: Option<&'a str>,
    /// `depends` value (comma-separated IDs).
    pub depends: Option<&'a str>,
    /// `files` value.
    pub files: Option<&'a str>,
    /// `read` value: the paths to look at but not change (`R-DETAIL-1`).
    pub read: Option<&'a str>,
    /// `problem` value.
    pub problem: Option<&'a str>,
    /// `fix` value.
    pub fix: Option<&'a str>,
    /// The steps, one per entry, as [`steps_from_text`] splits them (`R-DETAIL-1`).
    pub steps: &'a [String],
    /// `accept` value.
    pub accept: Option<&'a str>,
    /// `verify` value: the command that checks the task (`R-DETAIL-1`).
    pub verify: Option<&'a str>,
    /// Further `key: value` fields; keys that have their own member above are skipped.
    pub extra: &'a [(String, String)],
}

impl NewTask<'_> {
    /// Canonical lines of the new task block (`docs/format.md` §10), starting with a blank line.
    #[must_use]
    pub fn lines(&self, id_str: &str, date: &str, agent: &str) -> Vec<String> {
        use crate::doc::{CANONICAL_HEADING_SEPARATOR, CANONICAL_NOBODY_OWNER};
        let mut lines = vec![
            String::new(),
            format!("### {id_str}{CANONICAL_HEADING_SEPARATOR}{}", self.title),
            "- status: open".to_string(),
            format!("- owner: {CANONICAL_NOBODY_OWNER}"),
        ];
        lines.extend(priority_lines(
            self.priority,
            &[
                ("difficulty", self.difficulty),
                ("type", self.task_type),
                ("area", self.area),
            ],
        ));
        for (key, value) in [
            ("milestone", self.milestone),
            ("goal", self.goal),
            ("why", self.why),
            ("summary", self.summary),
            ("depends", self.depends),
            ("files", self.files),
            ("read", self.read),
            ("problem", self.problem),
            ("fix", self.fix),
        ] {
            if let Some(v) = value {
                lines.push(format!("- {key}: {v}"));
            }
        }
        if !self.steps.is_empty() {
            lines.push("- steps:".to_string());
            lines.extend(
                self.steps
                    .iter()
                    .enumerate()
                    .map(|(index, text)| format!("  {}. {text}", index + 1)),
            );
        }
        for (key, value) in [("accept", self.accept), ("verify", self.verify)] {
            if let Some(v) = value {
                lines.push(format!("- {key}: {v}"));
            }
        }
        let known = [
            "priority",
            "difficulty",
            "type",
            "area",
            "milestone",
            "goal",
            "why",
            "summary",
            "depends",
            "files",
            "read",
            "problem",
            "fix",
            "steps",
            "accept",
            "verify",
        ];
        for (k, v) in self.extra {
            if !known.contains(&k.as_str()) {
                lines.push(format!("- {k}: {v}"));
            }
        }
        lines.push(format!("- note ({date}, {agent}): added"));
        lines
    }
}
