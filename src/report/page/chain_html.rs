//! The closed part "Show chain" of a task's details (T-242; R-REPORT-7; T-228).
//!
//! [`push_chain`] writes the chain of one task from [`super::chain::Chain`] in the markup of
//! `docs/report-mockup.html`: a `details.chain` element, closed, with the groups "Before this task"
//! and "After this task", one `p.chain-line` per path and a count of the paths not shown. A step is
//! its state mark (or a milestone's "M"), its ID and its title, with its state in words for screen
//! readers and print. Every text from the file is escaped with [`escape`]; titles also go through
//! [`inline_code`], as the titles of the rest of the page do. The part needs no script.

use std::collections::HashMap;
use std::fmt::Write as _;

use super::chain::{Chain, MAX_COUNTED, Path, PathEnd, Step, StepState};
use super::entry::EntryView;
use super::text::inline_code;
use super::tree::{MilestoneState, MilestoneView, Tree};
use crate::report::html::escape;

/// The separator between two steps of a line: an arrow with a space on each side.
const ARROW: &str = " \u{2192} ";

/// The ellipsis of a cut path and of a loop back ("… back to T-005").
const ELLIPSIS: &str = "\u{2026}";

/// Which group a path belongs to: the paths through `depends` before the task, or the paths
/// through the entries that wait for it after the task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Group {
    Before,
    After,
}

/// Writes the closed part "Show chain" of a task (R-REPORT-7): the group of paths before the task
/// and the group of paths after it. A group with no path is left out, and so is its count of
/// paths not shown when there is none.
pub fn push_chain(h: &mut String, chain: &Chain) {
    h.push_str("<details class=\"chain\"><summary>Show chain</summary>\n");
    if !chain.before.is_empty() {
        h.push_str("<p class=\"lbl\">Before this task</p>\n");
        for path in &chain.before {
            push_line(h, path, Group::Before);
        }
        push_more(h, chain.more_before);
    }
    if !chain.after.is_empty() {
        h.push_str("<p class=\"lbl\">After this task</p>\n");
        for path in &chain.after {
            push_line(h, path, Group::After);
        }
        push_more(h, chain.more_after);
    }
    h.push_str("</details>\n");
}

/// Writes one path as a `p.chain-line`. A line before the task reads from its far end to the task,
/// and a line after the task from the task to its far end. A cut path is marked with "…" at the far
/// end of its line, and a loop with "… back to" at the end of its steps.
fn push_line(h: &mut String, path: &Path, group: Group) {
    let _ = writeln!(
        h,
        "<p class=\"chain-line\">{}</p>",
        line_parts(path, group).join(ARROW)
    );
}

/// The parts of one path's line, in the order they are read, before they are joined by the arrow.
fn line_parts(path: &Path, group: Group) -> Vec<String> {
    let (loop_id, steps) = shown_steps(path, group);
    let mut parts: Vec<String> = Vec::new();
    match group {
        Group::Before => {
            if path.cut {
                parts.push(ELLIPSIS.to_string());
            }
            parts.extend(steps.iter().map(step_html));
            if let Some(id) = loop_id {
                parts.push(back_to(id));
            }
            parts.push("<b>this task</b>".to_string());
        }
        Group::After => {
            parts.push("<b>this task</b>".to_string());
            parts.extend(steps.iter().map(step_html));
            if let Some(id) = loop_id {
                parts.push(back_to(id));
            }
            if path.cut {
                parts.push(ELLIPSIS.to_string());
            }
        }
    }
    parts
}

/// The steps of a path that are written as steps, and the ID of its loop when it ends in one.
///
/// A loop path repeats the ID it comes back to as its last step in walk order: the first step of a
/// line before the task, the last of a line after it. That step is not written as a step; the
/// "… back to" text names it instead. Any other step stays.
fn shown_steps(path: &Path, group: Group) -> (Option<&str>, &[Step]) {
    let PathEnd::Loop(id) = &path.end else {
        return (None, &path.steps);
    };
    let steps = match group {
        Group::Before => match path.steps.split_first() {
            Some((first, rest)) if first.id == *id => rest,
            _ => &path.steps,
        },
        Group::After => match path.steps.split_last() {
            Some((last, rest)) if last.id == *id => rest,
            _ => &path.steps,
        },
    };
    (Some(id.as_str()), steps)
}

/// The text "… back to T-005", with the ID as a `span.cid`.
fn back_to(id: &str) -> String {
    format!(
        "{ELLIPSIS} back to <span class=\"cid\">{}</span>",
        escape(id)
    )
}

/// One step of a line: a task, a question or an idea with its mark, a milestone with its "M", or an
/// ID that names no entry. An archived step is marked as such.
fn step_html(step: &Step) -> String {
    let mut out = match &step.state {
        StepState::Task(state) => format!(
            "<span class=\"mark {}\">{}</span> <span class=\"cid\">{}</span> {} <span class=\"sr\">({})</span>",
            state.class(),
            state.mark(),
            escape(&step.id),
            inline_code(&step.title),
            state.word(),
        ),
        StepState::Milestone(state) => format!(
            "<span class=\"ms-mark\" role=\"img\" aria-label=\"Milestone\">M</span> <span class=\"cid\">{}</span> {} <span class=\"muted\">({})</span>",
            escape(&step.id),
            inline_code(&step.title),
            milestone_words(*state),
        ),
        StepState::NotFound => format!(
            "<span class=\"cid\">{}</span> <span class=\"muted\">(not found)</span>",
            escape(&step.id),
        ),
    };
    if step.archived {
        out.push_str(" <span class=\"muted\">(archived)</span>");
    }
    out
}

/// A milestone's state in words, as the tree shows it (without its date).
const fn milestone_words(state: MilestoneState) -> &'static str {
    match state {
        MilestoneState::NotStarted => "not started",
        MilestoneState::InProgress => "in progress",
        MilestoneState::Finished(_) => "finished",
        MilestoneState::Cancelled(_) => "cancelled",
    }
}

/// The count of paths not shown, after a group's lines (see [`more_text`]).
fn push_more(h: &mut String, more: usize) {
    if let Some(text) = more_text(more) {
        let _ = writeln!(h, "<p class=\"muted\">{text}</p>");
    }
}

/// The text of the count of paths not shown: "and 1 more path", "and 3 more paths", or "and more
/// than 100 more paths" from 101 on. `None` for none.
fn more_text(more: usize) -> Option<String> {
    match more {
        0 => None,
        1 => Some("and 1 more path".to_string()),
        n if n < MAX_COUNTED => Some(format!("and {n} more paths")),
        _ => Some(format!("and more than {} more paths", MAX_COUNTED - 1)),
    }
}

/// Every part of the page's chains, each written once (R-REPORT-7). Position 0 is "this task" and
/// position 1 the ellipsis, so every table starts the same.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StepTable {
    items: Vec<String>,
    positions: HashMap<String, usize>,
}

impl StepTable {
    /// An empty table, with "this task" at position 0 and the ellipsis at position 1.
    #[must_use]
    pub fn new() -> Self {
        let mut table = Self {
            items: Vec::new(),
            positions: HashMap::new(),
        };
        table.position("<b>this task</b>");
        table.position(ELLIPSIS);
        table
    }

    /// The position of `html` in the table. A part that is not in it yet is added at the end.
    pub fn position(&mut self, html: &str) -> usize {
        if let Some(&pos) = self.positions.get(html) {
            return pos;
        }
        let pos = self.items.len();
        self.items.push(html.to_string());
        self.positions.insert(html.to_string(), pos);
        pos
    }

    /// The parts of the table, in position order.
    #[must_use]
    pub fn items(&self) -> &[String] {
        &self.items
    }
}

impl Default for StepTable {
    fn default() -> Self {
        Self::new()
    }
}

/// One task's chain as positions in a [`StepTable`]: what [`push_chain_part`] writes, and what the
/// page's script draws from it when the part is opened.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChainCode {
    /// The lines before the task: each line's table positions joined by ",", and the lines joined
    /// by ";". Empty when the group has no line.
    pub before: String,
    /// The position of the count of paths not shown before the task, such as "and 3 more paths".
    pub more_before: Option<usize>,
    /// The lines after the task, written as `before` is.
    pub after: String,
    /// The position of the count of paths not shown after the task.
    pub more_after: Option<usize>,
    /// The IDs that the task waits for, in the order written.
    pub waits_for: Vec<String>,
    /// The IDs of the entries that wait for the task, in file order.
    pub waited_by: Vec<String>,
}

/// Encodes the chain of one task with the positions of its parts in `table` (R-REPORT-7). Each part
/// is added to the table once, however many lines hold it.
pub fn encode_chain(chain: &Chain, table: &mut StepTable) -> ChainCode {
    let (before, more_before) =
        encode_group(&chain.before, chain.more_before, Group::Before, table);
    let (after, more_after) = encode_group(&chain.after, chain.more_after, Group::After, table);
    ChainCode {
        before,
        more_before,
        after,
        more_after,
        waits_for: chain.waits_for.clone(),
        waited_by: chain.waited_by.clone(),
    }
}

/// The lines of one group as positions, and the position of its count of paths not shown. A group
/// with no path has no lines and no count.
fn encode_group(
    paths: &[Path],
    more: usize,
    group: Group,
    table: &mut StepTable,
) -> (String, Option<usize>) {
    if paths.is_empty() {
        return (String::new(), None);
    }
    let mut lines = Vec::new();
    for path in paths {
        let mut positions = Vec::new();
        for part in line_parts(path, group) {
            positions.push(table.position(&part).to_string());
        }
        lines.push(positions.join(","));
    }
    let more_pos = more_text(more).map(|text| table.position(&text));
    (lines.join(";"), more_pos)
}

/// Sets the chain of every task of `tree` as positions in `table` (R-REPORT-7), in the order
/// `chain::fill_chains` walks the tree: other work first, then each milestone's tasks and then its
/// milestones. Each entry with a chain gets its `chain_code`; the others keep `None`.
pub fn encode_chains(tree: &mut Tree, table: &mut StepTable) {
    encode_in(&mut tree.other, table);
    encode_below(&mut tree.milestones, table);
}

/// Encodes the tasks of each milestone in `milestones`, and then those below it.
fn encode_below(milestones: &mut [MilestoneView], table: &mut StepTable) {
    for milestone in milestones {
        encode_in(&mut milestone.tasks, table);
        encode_below(&mut milestone.milestones, table);
    }
}

/// Encodes the chain of each entry in `entries` that has one.
fn encode_in(entries: &mut [EntryView], table: &mut StepTable) {
    for entry in entries {
        if let Some(chain) = &entry.chain {
            entry.chain_code = Some(encode_chain(chain, table));
        }
    }
}

/// Writes the closed part "Show chain" of a task as the page writes it (R-REPORT-7): the positions
/// of its lines in data attributes, which the script draws when the part is opened, and the IDs
/// that the task waits for and that wait for it, which show without scripts.
pub fn push_chain_part(h: &mut String, code: &ChainCode) {
    h.push_str("<details class=\"chain\"");
    if !code.before.is_empty() {
        let _ = write!(h, " data-b=\"{}\"", code.before);
    }
    if let Some(n) = code.more_before {
        let _ = write!(h, " data-bm=\"{n}\"");
    }
    if !code.after.is_empty() {
        let _ = write!(h, " data-a=\"{}\"", code.after);
    }
    if let Some(n) = code.more_after {
        let _ = write!(h, " data-am=\"{n}\"");
    }
    h.push_str("><summary>Show chain</summary>\n");
    h.push_str("<p class=\"muted chain-noscript\">The full chain needs scripts.");
    push_ids(h, " Waits for: ", &code.waits_for);
    push_ids(h, " Waited for by: ", &code.waited_by);
    h.push_str("</p>\n</details>\n");
}

/// Writes `label`, the IDs as `span.cid` elements joined by ", ", and a closing ".", when there is
/// any ID.
fn push_ids(h: &mut String, label: &str, ids: &[String]) {
    if ids.is_empty() {
        return;
    }
    let spans: Vec<String> = ids
        .iter()
        .map(|id| format!("<span class=\"cid\">{}</span>", escape(id)))
        .collect();
    let _ = write!(h, "{label}{}.", spans.join(", "));
}

#[cfg(test)]
mod tests {
    use chrono::DateTime;

    use super::*;
    use crate::doc::Document;
    use crate::ops::OpsConfig;
    use crate::report::page::chain::ChainIndex;
    use crate::report::page::entry::{Ctx, State};

    fn task(id: &str, title: &str, state: State) -> Step {
        Step {
            id: id.to_string(),
            title: title.to_string(),
            state: StepState::Task(state),
            archived: false,
        }
    }

    fn path(steps: Vec<Step>) -> Path {
        Path {
            steps,
            cut: false,
            end: PathEnd::Open,
        }
    }

    fn chain(before: Vec<Path>, after: Vec<Path>) -> Chain {
        Chain {
            before,
            more_before: 0,
            after,
            more_after: 0,
            waits_for: Vec::new(),
            waited_by: Vec::new(),
        }
    }

    /// What the page's script draws when a closed chain part is opened (R-REPORT-7): the lines of
    /// `code`, read back from the positions in `table`.
    fn draw(code: &ChainCode, table: &StepTable) -> String {
        use std::fmt::Write as _;

        let items = table.items();
        let mut out = String::from("<details class=\"chain\"><summary>Show chain</summary>\n");
        let groups = [
            ("Before this task", &code.before, code.more_before),
            ("After this task", &code.after, code.more_after),
        ];
        for (label, lines, more) in groups {
            if lines.is_empty() {
                continue;
            }
            let _ = writeln!(out, "<p class=\"lbl\">{label}</p>");
            for line in lines.split(';') {
                let parts: Vec<&str> = line
                    .split(',')
                    .map(|pos| items[pos.parse::<usize>().unwrap()].as_str())
                    .collect();
                let _ = writeln!(out, "<p class=\"chain-line\">{}</p>", parts.join(ARROW));
            }
            if let Some(n) = more {
                let _ = writeln!(out, "<p class=\"muted\">{}</p>", items[n]);
            }
        }
        out.push_str("</details>\n");
        out
    }

    fn html_of(chain: &Chain) -> String {
        let mut table = StepTable::new();
        let code = encode_chain(chain, &mut table);
        draw(&code, &table)
    }

    #[test]
    fn the_closed_part_has_both_groups_in_order() {
        let html = html_of(&chain(
            vec![path(vec![
                task("T-001", "Define the grammar", State::Done),
                task("T-002", "Split the text", State::Done),
            ])],
            vec![path(vec![
                task("T-003", "Emit the vertex stage", State::InProgress),
                task("T-004", "Link the stages", State::Waiting),
            ])],
        ));
        assert_eq!(
            html,
            concat!(
                "<details class=\"chain\"><summary>Show chain</summary>\n",
                "<p class=\"lbl\">Before this task</p>\n",
                "<p class=\"chain-line\"><span class=\"mark done\">\u{2713}</span> <span class=\"cid\">T-001</span> Define the grammar <span class=\"sr\">(done)</span> \u{2192} <span class=\"mark done\">\u{2713}</span> <span class=\"cid\">T-002</span> Split the text <span class=\"sr\">(done)</span> \u{2192} <b>this task</b></p>\n",
                "<p class=\"lbl\">After this task</p>\n",
                "<p class=\"chain-line\"><b>this task</b> \u{2192} <span class=\"mark prog\">\u{25CF}</span> <span class=\"cid\">T-003</span> Emit the vertex stage <span class=\"sr\">(in progress)</span> \u{2192} <span class=\"mark wait\">\u{25D0}</span> <span class=\"cid\">T-004</span> Link the stages <span class=\"sr\">(waiting)</span></p>\n",
                "</details>\n",
            )
        );
    }

    #[test]
    fn a_group_without_paths_is_left_out() {
        let html = html_of(&chain(
            Vec::new(),
            vec![path(vec![task("T-002", "Trim the wick", State::ToDo)])],
        ));
        assert!(!html.contains("Before this task"));
        assert!(html.contains("<p class=\"lbl\">After this task</p>"));
    }

    #[test]
    fn a_milestone_step_has_the_milestone_marker_and_its_state_in_words() {
        let milestone = |state| Step {
            id: "T-150".to_string(),
            title: "Develop the renderer".to_string(),
            state: StepState::Milestone(state),
            archived: false,
        };
        let html = html_of(&chain(
            vec![path(vec![milestone(MilestoneState::InProgress)])],
            vec![path(vec![milestone(MilestoneState::Finished(None))])],
        ));
        assert!(html.contains(
            "<span class=\"ms-mark\" role=\"img\" aria-label=\"Milestone\">M</span> <span class=\"cid\">T-150</span> Develop the renderer <span class=\"muted\">(in progress)</span>"
        ));
        assert!(html.contains(
            "<span class=\"cid\">T-150</span> Develop the renderer <span class=\"muted\">(finished)</span>"
        ));
        assert!(!html.contains("class=\"mark"));
    }

    #[test]
    fn every_milestone_state_has_its_words() {
        assert_eq!(milestone_words(MilestoneState::NotStarted), "not started");
        assert_eq!(milestone_words(MilestoneState::InProgress), "in progress");
        assert_eq!(milestone_words(MilestoneState::Finished(None)), "finished");
        assert_eq!(
            milestone_words(MilestoneState::Cancelled(None)),
            "cancelled"
        );
    }

    #[test]
    fn a_not_found_step_is_an_id_and_not_found_in_muted_text() {
        let missing = Step {
            id: "T-999".to_string(),
            title: String::new(),
            state: StepState::NotFound,
            archived: false,
        };
        let html = html_of(&chain(vec![path(vec![missing])], Vec::new()));
        assert!(html.contains(
            "<span class=\"cid\">T-999</span> <span class=\"muted\">(not found)</span> \u{2192} <b>this task</b>"
        ));
    }

    #[test]
    fn an_archived_step_adds_archived_after_its_state() {
        let mut archived = task("T-010", "Older part", State::Done);
        archived.archived = true;
        let html = html_of(&chain(vec![path(vec![archived])], Vec::new()));
        assert!(html.contains(
            "<span class=\"sr\">(done)</span> <span class=\"muted\">(archived)</span> \u{2192} <b>this task</b>"
        ));
    }

    #[test]
    fn a_cut_before_line_starts_with_an_ellipsis() {
        let cut = Path {
            steps: vec![task("T-001", "Far away", State::Done)],
            cut: true,
            end: PathEnd::Open,
        };
        let html = html_of(&chain(vec![cut], Vec::new()));
        assert!(html.contains(
            "<p class=\"chain-line\">\u{2026} \u{2192} <span class=\"mark done\">\u{2713}</span> <span class=\"cid\">T-001</span> Far away"
        ));
    }

    #[test]
    fn a_cut_after_line_ends_with_an_ellipsis_after_the_task() {
        // The steps nearest the task are kept, so the cut is at the far end, after the task.
        let cut = Path {
            steps: vec![task("T-003", "Near", State::ToDo)],
            cut: true,
            end: PathEnd::Open,
        };
        let html = html_of(&chain(Vec::new(), vec![cut]));
        assert!(html.contains(
            "<p class=\"chain-line\"><b>this task</b> \u{2192} <span class=\"mark todo\">\u{25CB}</span> <span class=\"cid\">T-003</span> Near <span class=\"sr\">(to do)</span> \u{2192} \u{2026}</p>"
        ));
    }

    #[test]
    fn a_loop_before_the_task_names_the_id_it_comes_back_to() {
        // T-001 waits for T-002, which waits for T-001: the walk repeats T-001 as its first step.
        let looped = Path {
            steps: vec![
                task("T-001", "Light the lamp", State::ToDo),
                task("T-002", "Trim the wick", State::ToDo),
            ],
            cut: false,
            end: PathEnd::Loop("T-001".to_string()),
        };
        let html = html_of(&chain(vec![looped], Vec::new()));
        assert!(html.contains(
            "<p class=\"chain-line\"><span class=\"mark todo\">\u{25CB}</span> <span class=\"cid\">T-002</span> Trim the wick <span class=\"sr\">(to do)</span> \u{2192} \u{2026} back to <span class=\"cid\">T-001</span> \u{2192} <b>this task</b></p>"
        ));
    }

    #[test]
    fn a_loop_after_the_task_ends_with_the_id_it_comes_back_to() {
        let looped = Path {
            steps: vec![
                task("T-002", "Trim the wick", State::ToDo),
                task("T-001", "Light the lamp", State::ToDo),
            ],
            cut: false,
            end: PathEnd::Loop("T-001".to_string()),
        };
        let html = html_of(&chain(Vec::new(), vec![looped]));
        assert!(html.contains(
            "<p class=\"chain-line\"><b>this task</b> \u{2192} <span class=\"mark todo\">\u{25CB}</span> <span class=\"cid\">T-002</span> Trim the wick <span class=\"sr\">(to do)</span> \u{2192} \u{2026} back to <span class=\"cid\">T-001</span></p>"
        ));
    }

    #[test]
    fn a_loop_from_the_index_is_written_without_its_repeated_step() {
        // The real walk of `chain_of`: T-001 and T-002 wait for each other.
        let text = "### T-001 · Light the lamp\n- status: open\n- depends: T-002\n### T-002 · Trim the wick\n- status: open\n- depends: T-001\n";
        let doc = Document::parse_bytes(text.as_bytes()).unwrap();
        let cfg = OpsConfig::default();
        let now = DateTime::parse_from_rfc3339("2026-11-21T15:00:00+01:00").unwrap();
        let ctx = Ctx {
            doc: &doc,
            archive: None,
            cfg: &cfg,
            now,
        };
        let index = ChainIndex::new(&doc, None, &ctx);
        let html = html_of(&index.chain_of("T-001").unwrap());
        assert!(html.contains(
            "<p class=\"chain-line\"><span class=\"mark todo\">\u{25CB}</span> <span class=\"cid\">T-002</span> Trim the wick <span class=\"sr\">(to do)</span> \u{2192} \u{2026} back to <span class=\"cid\">T-001</span> \u{2192} <b>this task</b></p>"
        ));
        assert!(html.contains(
            "<p class=\"chain-line\"><b>this task</b> \u{2192} <span class=\"mark todo\">\u{25CB}</span> <span class=\"cid\">T-002</span> Trim the wick <span class=\"sr\">(to do)</span> \u{2192} \u{2026} back to <span class=\"cid\">T-001</span></p>"
        ));
    }

    #[test]
    fn the_more_text_says_one_path_five_paths_or_more_than_a_hundred() {
        let line = || path(vec![task("T-002", "Trim the wick", State::ToDo)]);
        let with_more = |more: usize| {
            let mut c = chain(vec![line()], vec![line()]);
            c.more_before = more;
            c.more_after = more;
            html_of(&c)
        };
        let one = with_more(1);
        assert_eq!(one.matches("and 1 more path</p>").count(), 2);
        assert!(!one.contains("and 1 more paths"));

        let five = with_more(5);
        assert_eq!(five.matches("and 5 more paths</p>").count(), 2);

        let hundred = with_more(100);
        assert!(hundred.contains("and 100 more paths</p>"));

        let many = with_more(101);
        assert_eq!(many.matches("and more than 100 more paths</p>").count(), 2);
        assert!(!many.contains("and 101 more paths"));
    }

    #[test]
    fn no_more_text_without_a_count() {
        let html = html_of(&chain(
            vec![path(vec![task("T-002", "Trim", State::ToDo)])],
            Vec::new(),
        ));
        assert!(!html.contains("more path"));
    }

    #[test]
    fn a_title_with_script_is_escaped() {
        let hostile = task(
            "T-001",
            "<script>alert(1)</script> & \"quoted\"",
            State::ToDo,
        );
        let html = html_of(&chain(vec![path(vec![hostile])], Vec::new()));
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;alert(1)&lt;/script&gt; &amp; &quot;quoted&quot;"));
    }

    #[test]
    fn a_title_with_backticks_shows_code() {
        let coded = task("T-001", "Run `todo add` first", State::ToDo);
        let html = html_of(&chain(vec![path(vec![coded])], Vec::new()));
        assert!(html.contains("Run <code>todo add</code> first"));
    }

    #[test]
    fn a_new_table_starts_with_this_task_and_the_ellipsis() {
        let table = StepTable::new();
        assert_eq!(table.items(), ["<b>this task</b>", "\u{2026}"]);
    }

    #[test]
    fn a_step_in_several_lines_and_chains_is_in_the_table_once() {
        let shared = || task("T-001", "Light the lamp", State::ToDo);
        let first = chain(
            vec![
                path(vec![shared(), task("T-002", "Trim the wick", State::ToDo)]),
                path(vec![shared(), task("T-003", "Fill the oil", State::ToDo)]),
            ],
            Vec::new(),
        );
        let second = chain(vec![path(vec![shared()])], Vec::new());
        let mut table = StepTable::new();
        let first_code = encode_chain(&first, &mut table);
        let second_code = encode_chain(&second, &mut table);

        let holding = table
            .items()
            .iter()
            .filter(|item| item.contains("T-001"))
            .count();
        assert_eq!(holding, 1);
        // This task, the ellipsis, T-001, T-002 and T-003.
        assert_eq!(table.items().len(), 5);
        assert_eq!(first_code.before, "2,3,0;2,4,0");
        assert_eq!(second_code.before, "2,0");
    }

    #[test]
    fn a_closed_part_with_positions_and_no_count_is_written_as_the_page_writes_it() {
        let code = ChainCode {
            before: "2,0".to_string(),
            waits_for: vec!["T-001".to_string()],
            ..ChainCode::default()
        };
        let mut h = String::new();
        push_chain_part(&mut h, &code);
        assert_eq!(
            h,
            concat!(
                "<details class=\"chain\" data-b=\"2,0\"><summary>Show chain</summary>\n",
                "<p class=\"muted chain-noscript\">The full chain needs scripts. Waits for: <span class=\"cid\">T-001</span>.</p>\n",
                "</details>\n",
            )
        );
    }

    #[test]
    fn a_count_of_paths_not_shown_is_a_table_part() {
        let mut c = chain(
            vec![path(vec![task("T-002", "Trim the wick", State::ToDo)])],
            Vec::new(),
        );
        c.more_before = 3;
        let mut table = StepTable::new();
        let code = encode_chain(&c, &mut table);
        let pos = code.more_before.unwrap();
        assert_eq!(table.items()[pos].as_str(), "and 3 more paths");
    }

    #[test]
    fn an_id_waited_for_by_is_escaped_in_the_part() {
        let code = ChainCode {
            waited_by: vec!["T-<9>".to_string()],
            ..ChainCode::default()
        };
        let mut h = String::new();
        push_chain_part(&mut h, &code);
        assert!(h.contains(" Waited for by: <span class=\"cid\">T-&lt;9&gt;</span>."));
        assert!(!h.contains("T-<9>"));
    }

    #[test]
    fn the_page_holds_each_step_once_and_each_chain_as_positions() {
        // T-002 waits for T-001, and T-003 waits for T-002; T-004 has no chain.
        let text = "### T-001 · Light the lamp\n- status: open\n\
            ### T-002 · Trim the wick\n- status: open\n- depends: T-001\n\
            ### T-003 · Fill the oil\n- status: open\n- depends: T-002\n\
            ### T-004 · Sweep the floor\n- status: open\n";
        let doc = Document::parse_bytes(text.as_bytes()).unwrap();
        let cfg = OpsConfig::default();
        let now = DateTime::parse_from_rfc3339("2026-11-21T15:00:00+01:00").unwrap();
        let page = crate::report::page::build(&doc, None, &cfg, now, "TODO.md");

        assert_eq!(&page.chain_steps[..2], ["<b>this task</b>", "\u{2026}"]);
        for entry in &page.tree.other[..3] {
            assert!(entry.chain_code.is_some(), "{} has a chain", entry.id);
        }
        // T-004 waits for nothing and nothing waits for it.
        assert_eq!(page.tree.other[3].chain_code, None);

        let code = page.tree.other[1].chain_code.as_ref().unwrap();
        let lines: Vec<Vec<&str>> = code
            .before
            .split(';')
            .map(|line| {
                line.split(',')
                    .map(|pos| page.chain_steps[pos.parse::<usize>().unwrap()].as_str())
                    .collect()
            })
            .collect();
        assert_eq!(lines.len(), 1);
        assert!(lines[0][0].contains("<span class=\"cid\">T-001</span>"));
        assert_eq!(lines[0][1], "<b>this task</b>");
        assert_eq!(code.waits_for, ["T-001"]);
    }
}
