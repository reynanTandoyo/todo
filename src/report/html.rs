//! Writes the planning part of the project page (For the planner, R-REPORT-3) and the unfinished
//! tasks per area. [`crate::report::page`] writes the rest of the page and calls both.
//!
//! These parts have no script, no form, no button and nothing loaded from the network. Every text that
//! comes from a task list goes through [`escape`], so a title such as `<script>` is shown as text.
//!
//! [`Scope`] keeps the anchor IDs of a set of lists apart and sets the heading level of its sections;
//! [`SINGLE`] is the scope of the project page.

use std::fmt::Write as _;

use crate::report::model::{AreaCount, LevelCount, LevelCounts, Page, PlanRow, Planning};

/// The old stylesheet (`style.css`). No page copies it any more; T-341 removes it.
pub const STYLE: &str = include_str!("style.css");

/// Where a set of lists sits on a page. `prefix` goes in front of every anchor ID, so that two sets of
/// lists on one page do not clash; `level` is the heading level of their sections.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Scope<'a> {
    prefix: &'a str,
    level: u8,
}

/// The scope of the single-project page: no prefix, sections under `h2`.
pub(crate) const SINGLE: Scope<'static> = Scope {
    prefix: "",
    level: 2,
};

impl Scope<'_> {
    /// The anchor ID of a section, such as `work`.
    fn section_id(&self, name: &str) -> String {
        format!("{}{name}", self.prefix)
    }

    /// The anchor ID of an entry, such as `e-T-001`.
    fn entry_id(&self, id: &str) -> String {
        format!("{}e-{id}", self.prefix)
    }
}

/// Escapes text for an HTML text node or a quoted attribute value.
#[must_use]
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// The planning state (`R-REPORT-3`): open tasks per level, what is not ready for lack of detail, what
/// was given back and why, what is kept above the target level, and the waves. Each count is the one
/// `todo plan` and `todo waves` give.
pub(crate) fn push_planning(h: &mut String, page: &Page, scope: Scope<'_>) {
    section_start(h, scope, "planning", "Planning");
    let planning: &Planning = &page.planning;
    let sub = scope.level + 1;
    let _ = writeln!(
        h,
        "<p class=\"hint\">What the planner still has to do. The target level is {}: a task at or below it needs complete detail before a worker is handed it.</p>",
        escape(&planning.target)
    );

    let _ = writeln!(h, "<h{sub}>Open tasks per level</h{sub}>");
    h.push_str("<p class=\"hint\">Open, claimed or blocked tasks, counted by their level.</p>\n");
    push_level_counts(h, &page.levels);

    let _ = writeln!(
        h,
        "<h{sub}>Not ready for lack of detail ({})</h{sub}>",
        planning.not_ready.len()
    );
    if planning.not_ready.is_empty() {
        h.push_str(
            "<p class=\"empty\">Every task at or below the target level has its detail.</p>\n",
        );
    } else {
        h.push_str("<ul class=\"card-list\">\n");
        for item in &planning.not_ready {
            h.push_str("<li>");
            push_plan_row(h, &item.row, scope);
            if !item.missing.is_empty() {
                let missing: Vec<String> = item.missing.iter().map(|m| escape(m)).collect();
                let _ = write!(
                    h,
                    " <span class=\"reason\">missing: {}</span>",
                    missing.join(", ")
                );
            }
            h.push_str("</li>\n");
        }
        h.push_str("</ul>\n");
    }

    let _ = writeln!(
        h,
        "<h{sub}>Given back to the planner ({})</h{sub}>",
        planning.given_back.len()
    );
    if planning.given_back.is_empty() {
        h.push_str("<p class=\"empty\">Nothing given back.</p>\n");
    } else {
        h.push_str("<ul class=\"card-list\">\n");
        for item in &planning.given_back {
            h.push_str("<li>");
            push_plan_row(h, &item.row, scope);
            let _ = write!(
                h,
                " <span class=\"reason\">{}</span> <span class=\"chip\">attempts {}</span>",
                escape(&item.problem),
                escape(&item.attempts)
            );
            h.push_str("</li>\n");
        }
        h.push_str("</ul>\n");
    }

    let _ = writeln!(
        h,
        "<h{sub}>Kept above the target level on purpose ({})</h{sub}>",
        planning.kept_on_purpose.len()
    );
    if planning.kept_on_purpose.is_empty() {
        h.push_str("<p class=\"empty\">Nothing kept above the target level.</p>\n");
    } else {
        h.push_str("<ul class=\"card-list\">\n");
        for item in &planning.kept_on_purpose {
            h.push_str("<li>");
            push_plan_row(h, &item.row, scope);
            let _ = write!(h, " <span class=\"reason\">{}</span>", escape(&item.reason));
            h.push_str("</li>\n");
        }
        h.push_str("</ul>\n");
    }

    let _ = writeln!(h, "<h{sub}>Waves</h{sub}>");
    if planning.waves == 0 {
        h.push_str("<p class=\"empty\">No unfinished task, so no waves.</p>\n");
    } else {
        let _ = writeln!(
            h,
            "<p>{} in all. Wave 1 holds {} in {}.</p>",
            counted(planning.waves, "wave", "waves"),
            counted(planning.wave1_tasks, "task", "tasks"),
            counted(planning.wave1_lanes, "lane", "lanes")
        );
    }
    h.push_str("</section>\n");
}

/// A task of the planning state: its ID and title, linked to its row when the page shows it, then its
/// level.
fn push_plan_row(h: &mut String, row: &PlanRow, scope: Scope<'_>) {
    let name = format!("{} \u{00B7} {}", row.id, row.title);
    if row.linked {
        let _ = write!(
            h,
            "<a href=\"#{}\">{}</a>",
            escape(&scope.entry_id(&row.id)),
            escape(&name)
        );
    } else {
        let _ = write!(h, "<span>{}</span>", escape(&name));
    }
    if let Some(level) = &row.level {
        let _ = write!(
            h,
            " <span class=\"chip\" title=\"level\">{}</span>",
            escape(level)
        );
    }
}

/// Unfinished tasks per level: each configured level, then the tasks without a level and those whose
/// level is not configured, when there are any.
fn push_level_counts(h: &mut String, levels: &LevelCounts) {
    h.push_str("<ul class=\"areas levels\">\n");
    for LevelCount { level, count } in &levels.levels {
        let _ = writeln!(
            h,
            "<li><span>{}</span><span class=\"count\">{count}</span></li>",
            escape(level)
        );
    }
    if levels.no_level > 0 {
        let _ = writeln!(
            h,
            "<li><span class=\"muted\">no level</span><span class=\"count\">{}</span></li>",
            levels.no_level
        );
    }
    if levels.other > 0 {
        let _ = writeln!(
            h,
            "<li><span class=\"muted\">level not configured</span><span class=\"count\">{}</span></li>",
            levels.other
        );
    }
    h.push_str("</ul>\n");
}

/// `count` with the singular or the plural word, such as `1 wave` or `3 waves`.
fn counted(count: usize, singular: &str, plural: &str) -> String {
    let word = if count == 1 { singular } else { plural };
    format!("{count} {word}")
}

/// Opens a section with its anchor and its heading, at the heading level of `scope`.
fn section_start(h: &mut String, scope: Scope<'_>, name: &str, heading: &str) {
    let level = scope.level;
    let _ = writeln!(
        h,
        "<section id=\"{}\">\n<h{level}>{}</h{level}>",
        escape(&scope.section_id(name)),
        escape(heading)
    );
}

pub(crate) fn push_areas(h: &mut String, page: &Page, scope: Scope<'_>) {
    section_start(h, scope, "areas", "Unfinished tasks per area");
    h.push_str("<p class=\"hint\">Open, claimed or blocked tasks, counted by their area.</p>\n");
    if page.areas.is_empty() && page.no_area == 0 {
        h.push_str("<p class=\"empty\">No unfinished tasks.</p>\n");
    } else {
        h.push_str("<ul class=\"areas\">\n");
        for AreaCount { area, count } in &page.areas {
            let _ = writeln!(
                h,
                "<li><span>{}</span><span class=\"count\">{count}</span></li>",
                escape(area)
            );
        }
        if page.no_area > 0 {
            let _ = writeln!(
                h,
                "<li><span class=\"muted\">no area</span><span class=\"count\">{}</span></li>",
                page.no_area
            );
        }
        h.push_str("</ul>\n");
    }
    h.push_str("</section>\n");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escape_covers_every_markup_character() {
        assert_eq!(
            escape("<script>alert(\"x\" & 'y')</script>"),
            "&lt;script&gt;alert(&quot;x&quot; &amp; &#39;y&#39;)&lt;/script&gt;"
        );
    }

    #[test]
    fn style_has_light_dark_and_narrow_rules() {
        assert!(STYLE.contains("prefers-color-scheme: dark"));
        assert!(STYLE.contains("max-width: 600px"));
        assert!(!STYLE.contains("@import"));
        assert!(!STYLE.contains("url("));
    }

    #[test]
    fn scopes_keep_the_ids_of_two_sets_of_lists_apart() {
        assert_eq!(SINGLE.entry_id("T-001"), "e-T-001");
        assert_eq!(SINGLE.section_id("work"), "work");
        let prefixed = Scope {
            prefix: "p1-",
            level: 3,
        };
        assert_eq!(prefixed.entry_id("T-001"), "p1-e-T-001");
        assert_eq!(prefixed.section_id("work"), "p1-work");
    }
}
