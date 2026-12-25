//! What the planning part of the project page shows, decided from the parsed task lists (T-092;
//! R-REPORT-1, R-REPORT-3).
//!
//! The model is built once per run and holds plain text, so the HTML writer only escapes and lays
//! it out. Read-only: nothing here changes a document.

use std::collections::BTreeMap;

use crate::doc::{Document, EntryKind, NO_REASON, Status, Task};
use crate::ops::OpsConfig;
use crate::ops::plan::build_plan;
use crate::ops::waves::{detail_gaps, plan_waves};

/// Title used when `TODO.md` has no `# ` heading before its first section.
const DEFAULT_TITLE: &str = "Tasks";

/// Everything the project page takes from the task lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// The first `# ` heading of `TODO.md`, or [`DEFAULT_TITLE`].
    pub title: String,
    /// Unfinished tasks (open, claimed or blocked) per area, in area order; `no_area` is shown last.
    pub areas: Vec<AreaCount>,
    /// Unfinished tasks that have no area.
    pub no_area: usize,
    /// Unfinished tasks per level (`R-LEVEL-1`, `R-REPORT-3`), as the planner counts them.
    pub levels: LevelCounts,
    /// The planning state: what the planner still has to do (`R-LEVEL-2`, `R-REPORT-3`).
    pub planning: Planning,
    /// The titles of the open, claimed or blocked ideas of `TODO.md`, in file order (More, Ideas).
    pub ideas: Vec<String>,
}

/// Unfinished tasks in one area.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AreaCount {
    /// The area as the first task in it wrote it.
    pub area: String,
    pub count: usize,
}

/// Unfinished tasks per level, in the order of `difficulties` (`R-LEVEL-1`). Every configured level is
/// listed, even at zero; a task whose level is not configured is counted apart.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelCounts {
    pub levels: Vec<LevelCount>,
    /// Unfinished tasks without a level.
    pub no_level: usize,
    /// Unfinished tasks whose level is not one of `difficulties`.
    pub other: usize,
}

/// Unfinished tasks at one level.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LevelCount {
    /// The level as `difficulties` spells it.
    pub level: String,
    pub count: usize,
}

/// The planning state of a project, decided by the planner's list and the waves (`R-REPORT-3`), so
/// the page counts a task as `todo plan` and `todo waves` do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planning {
    /// The target level (`target_difficulty`); a task at or below it needs complete detail.
    pub target: String,
    /// Tasks at or below the target level that are not ready for lack of detail (`R-DETAIL-2`), in
    /// file order, each with what is missing.
    pub not_ready: Vec<NotReadyRow>,
    /// Tasks a worker gave back (`R-STUCK-1`), in file order, each with its problem and attempts.
    pub given_back: Vec<GivenBackRow>,
    /// Tasks kept above the target level on purpose (`R-LEVEL-3`), in file order, each with its reason.
    pub kept_on_purpose: Vec<KeptRow>,
    /// The number of waves (`R-WAVE-1`).
    pub waves: usize,
    /// The tasks in wave 1.
    pub wave1_tasks: usize,
    /// The lanes of wave 1 (`R-SCOPE-1`).
    pub wave1_lanes: usize,
}

/// A task in the planning state, as the planning part names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanRow {
    /// The canonical ID (`T-007`).
    pub id: String,
    pub title: String,
    /// The level as written, `None` when the task has none.
    pub level: Option<String>,
}

/// A task that is not ready for lack of detail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotReadyRow {
    pub row: PlanRow,
    /// What the detail rule lacks (`R-DETAIL-2`), as `detail_gaps` names it.
    pub missing: Vec<String>,
}

/// A task a worker gave back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GivenBackRow {
    pub row: PlanRow,
    /// The problem of the latest `stuck — <problem>` note, or [`NO_REASON`].
    pub problem: String,
    /// The `attempts` value as written, `0` when there is none.
    pub attempts: String,
}

/// A task kept above the target level on purpose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptRow {
    pub row: PlanRow,
    /// The reason of its `final` line, or [`NO_REASON`].
    pub reason: String,
}

/// Builds the page from the task list, its archive when there is one, and the configuration.
///
/// The archive is read only by the planning state (`build_plan`, `plan_waves`, `detail_gaps`); the
/// rest of the page comes from `TODO.md` alone.
#[must_use]
pub fn build_page(doc: &Document, archive: Option<&Document>, cfg: &OpsConfig) -> Page {
    let (areas, no_area) = area_counts(doc);
    Page {
        title: page_title(doc),
        areas,
        no_area,
        levels: level_counts(doc, cfg),
        planning: planning_state(doc, archive, cfg),
        ideas: idea_titles(doc),
    }
}

/// The first `# ` heading in the preamble of `doc`, or [`DEFAULT_TITLE`].
fn page_title(doc: &Document) -> String {
    doc.preamble_range
        .clone()
        .find_map(|idx| {
            doc.line_doc
                .lines
                .get(idx)
                .and_then(|line| line.text.strip_prefix("# "))
        })
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .unwrap_or(DEFAULT_TITLE)
        .to_string()
}

fn is_unfinished(status: Status) -> bool {
    matches!(status, Status::Open | Status::Claimed | Status::Blocked)
}

/// The titles of the open, claimed or blocked ideas of `doc`, in file order (More, Ideas).
fn idea_titles(doc: &Document) -> Vec<String> {
    doc.tasks
        .iter()
        .filter(|t| t.kind() == EntryKind::Idea && is_unfinished(t.status))
        .map(|t| t.title.clone())
        .collect()
}

/// Unfinished tasks per area, and how many unfinished tasks have no area (`R-REPORT-1`).
fn area_counts(doc: &Document) -> (Vec<AreaCount>, usize) {
    let mut by_area: BTreeMap<String, AreaCount> = BTreeMap::new();
    let mut no_area = 0;
    for task in doc
        .tasks
        .iter()
        .filter(|t| t.kind() == EntryKind::Task && is_unfinished(t.status))
    {
        match task
            .area
            .as_deref()
            .map(str::trim)
            .filter(|a| !a.is_empty())
        {
            Some(area) => {
                by_area
                    .entry(area.to_lowercase())
                    .or_insert_with(|| AreaCount {
                        area: area.to_string(),
                        count: 0,
                    })
                    .count += 1;
            }
            None => no_area += 1,
        }
    }
    (by_area.into_values().collect(), no_area)
}

/// Unfinished tasks per configured level, and those without a level or with one that is not
/// configured (`R-LEVEL-1`). The same tally as the open tasks of the areas, by level.
fn level_counts(doc: &Document, cfg: &OpsConfig) -> LevelCounts {
    let mut counts = LevelCounts {
        levels: cfg
            .difficulties
            .iter()
            .map(|level| LevelCount {
                level: level.clone(),
                count: 0,
            })
            .collect(),
        no_level: 0,
        other: 0,
    };
    for task in doc
        .tasks
        .iter()
        .filter(|t| t.kind() == EntryKind::Task && is_unfinished(t.status))
    {
        match (
            task.difficulty.as_deref(),
            cfg.difficulty_rank(task.difficulty.as_deref()),
        ) {
            (None, _) => counts.no_level += 1,
            (Some(_), Some(rank)) => {
                if let Some(level) = counts.levels.get_mut(rank) {
                    level.count += 1;
                }
            }
            (Some(_), None) => counts.other += 1,
        }
    }
    counts
}

/// The planning state of `doc` (`R-REPORT-3`), from `ops::plan` and `ops::waves`: the planner's
/// groups and the waves are the ones `todo plan` and `todo waves` show.
fn planning_state(doc: &Document, archive: Option<&Document>, cfg: &OpsConfig) -> Planning {
    let plan = build_plan(doc, archive, cfg, None);
    let row = |task: &Task| PlanRow {
        id: doc.id_config.format_id(task.id),
        title: task.title.clone(),
        level: task.difficulty.clone(),
    };
    let waves = plan_waves(doc, archive, None, cfg);
    let first = waves.waves.first();
    Planning {
        target: cfg.target_difficulty().to_string(),
        not_ready: plan
            .to_detail
            .iter()
            .map(|task| NotReadyRow {
                row: row(task),
                missing: detail_gaps(task, doc, archive, cfg),
            })
            .collect(),
        given_back: plan
            .given_back
            .iter()
            .map(|task| GivenBackRow {
                row: row(task),
                problem: task.blocked_reason().unwrap_or(NO_REASON).to_string(),
                attempts: task
                    .attempts
                    .as_deref()
                    .map(str::trim)
                    .filter(|value| !value.is_empty())
                    .unwrap_or("0")
                    .to_string(),
            })
            .collect(),
        kept_on_purpose: plan
            .kept_on_purpose
            .iter()
            .map(|task| KeptRow {
                row: row(task),
                reason: task
                    .final_reason
                    .clone()
                    .unwrap_or_else(|| NO_REASON.to_string()),
            })
            .collect(),
        waves: waves.waves.len(),
        wave1_tasks: first.map_or(0, |wave| wave.lanes.iter().map(Vec::len).sum()),
        wave1_lanes: first.map_or(0, |wave| wave.lanes.len()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_is_the_first_heading_of_the_preamble() {
        let with =
            Document::parse_bytes(b"# Harbour lights \xe2\x80\x94 tasks\n\n## Now\n").unwrap();
        assert_eq!(page_title(&with), "Harbour lights \u{2014} tasks");
        let without = Document::parse_bytes(b"## Now\n").unwrap();
        assert_eq!(page_title(&without), DEFAULT_TITLE);
    }
}
