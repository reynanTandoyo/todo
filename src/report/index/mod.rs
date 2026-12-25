//! What the page for every registered project shows from v1.11 (R-REPORT-2): what needs its owner
//! in any project, and one row per project. Reads only; nothing is written.

pub mod html;

use std::cmp::Reverse;
use std::path::Path;

use chrono::{DateTime, FixedOffset, NaiveDate};

use crate::error::Result;
use crate::ops::{file_label, read_optional_archive};
use crate::register::Project;
use crate::register::overview::{ProblemJson, load_todo_doc};
use crate::report::page::needs::Need;
use crate::report::page::recent::Event;
use crate::report::page::tree::Counts;

/// The page for every registered project, shown projects first (see [`build_index`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexPage {
    /// The clock at the build, formatted for people.
    pub as_of: String,
    /// The day of the build.
    pub today: NaiveDate,
    /// One row per registered project.
    pub projects: Vec<IndexProject>,
}

/// One registered project on the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexProject {
    /// The name the project is registered under.
    pub name: String,
    /// The absolute path of the project's `TODO.md`.
    pub path: String,
    /// The file of the project's own page, beside the index: `project-<n>.html`, `<n>` being its
    /// place in the register.
    pub file: String,
    /// The row's figures, or the problem that stops them.
    pub content: IndexContent,
    /// Problems that the single-project report warns about in this project's files.
    pub warnings: Vec<String>,
}

/// What the page shows for a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IndexContent {
    /// The project can be read.
    Shown(Box<Shown>),
    /// The project cannot be read (gone, not parsed, or in a newer format).
    Problem(ProblemJson),
}

/// A project that can be read, as the page shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    /// The `description` setting, when it is set.
    pub description: Option<String>,
    /// Tasks in each state, counted over `TODO.md`.
    pub counts: Counts,
    /// What waits for the owner in this project (Needs you).
    pub needs: Vec<Need>,
    /// Tasks done in the last 7 days, in `TODO.md` and the archive together.
    pub done_last_week: usize,
    /// The newest note date in `TODO.md` and the archive; `None` without a note.
    pub last_change: Option<NaiveDate>,
    /// The project's own page, as `todo report --html` writes it.
    pub html: String,
}

impl IndexProject {
    /// The project's figures when it can be read, else `None`.
    #[must_use]
    pub fn shown(&self) -> Option<&Shown> {
        match &self.content {
            IndexContent::Shown(shown) => Some(&**shown),
            IndexContent::Problem(_) => None,
        }
    }
}

/// The page for `projects` at `now`. Each project is read on its own: one that cannot be read
/// shows its problem, and the others are still shown. The rows come with shown projects first,
/// the newest change first, then shown projects without a change, then the projects with a
/// problem; each keeps its register position in `file`. Reads only; nothing is written.
#[must_use]
pub fn build_index(projects: &[Project], now: DateTime<FixedOffset>) -> IndexPage {
    let mut rows: Vec<IndexProject> = projects
        .iter()
        .enumerate()
        .map(|(position, project)| index_project(project, position, now))
        .collect();
    rows.sort_by_key(|row| {
        (
            rank(row),
            Reverse(row.shown().and_then(|shown| shown.last_change)),
        )
    });
    IndexPage {
        as_of: crate::report::page::as_of_text(now),
        today: now.date_naive(),
        projects: rows,
    }
}

/// The row of the project at `position` in the register (counted from 0).
fn index_project(project: &Project, position: usize, now: DateTime<FixedOffset>) -> IndexProject {
    let (content, warnings) = match read_project(Path::new(&project.path), now) {
        Ok((shown, warnings)) => (IndexContent::Shown(Box::new(shown)), warnings),
        Err(err) => (
            IndexContent::Problem(ProblemJson {
                code: err.code,
                message: err.message,
            }),
            Vec::new(),
        ),
    };
    IndexProject {
        name: project.name.clone(),
        path: project.path.clone(),
        file: format!("project-{}.html", position + 1),
        content,
        warnings,
    }
}

/// The place of a row in the order of the page: 0 for a shown project with a change, 1 for a shown
/// project without one, 2 for a project with a problem.
fn rank(row: &IndexProject) -> u8 {
    match row.shown() {
        Some(shown) if shown.last_change.is_some() => 0,
        Some(_) => 1,
        None => 2,
    }
}

/// Reads the `TODO.md` at `todo_path` and its archive, and builds the page of the project from
/// them. Returns the warnings the single-project report would print for the same files.
fn read_project(todo_path: &Path, now: DateTime<FixedOffset>) -> Result<(Shown, Vec<String>)> {
    let (cfg, doc) = load_todo_doc(todo_path)?;
    let archive = read_optional_archive(&cfg.archive_path(todo_path), cfg.id_config.clone())?;

    let shown = todo_path.display().to_string();
    let mut warnings: Vec<String> = doc
        .problems
        .iter()
        .map(|problem| problem.format_with_path(&shown))
        .collect();
    if let Some(archive) = &archive {
        warnings.extend(
            doc.check_archive_duplicates(archive)
                .iter()
                .map(|dup| dup.format_with_path(&shown)),
        );
    }

    let data =
        crate::report::page::build(&doc, archive.as_ref(), &cfg, now, &file_label(todo_path));
    let html = crate::report::page::html::render(&data);
    let done_last_week = data
        .recent
        .rows
        .iter()
        .chain(&data.recent.earlier)
        .filter(|(_, event)| matches!(event, Event::Done { .. }))
        .count();
    let last_change = doc
        .tasks
        .iter()
        .chain(archive.iter().flat_map(|archive| archive.tasks.iter()))
        .flat_map(|task| task.notes.iter())
        .map(|note| note.date)
        .max();
    let page = Shown {
        description: data.description,
        counts: data.counts,
        needs: data.needs,
        done_last_week,
        last_change,
        html,
    };
    Ok((page, warnings))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;
    use crate::error::ErrorCode;

    /// The clock of every test: 25 Dec 2026, 10:15.
    fn now() -> DateTime<FixedOffset> {
        DateTime::parse_from_rfc3339("2026-12-25T10:15:00+01:00").unwrap()
    }

    fn day(text: &str) -> NaiveDate {
        NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap()
    }

    /// A task with one note, `- note (<date>, worker-1): <note>`.
    fn task(id: &str, title: &str, status: &str, date: &str, note: &str) -> String {
        format!(
            "### {id} · {title}\n- status: {status}\n- owner: —\n- priority: P1\n\
             - note ({date}, worker-1): {note}\n\n"
        )
    }

    /// Writes an invented project `name` under `root` with the entries in `body`, and returns its
    /// register entry.
    fn project(root: &Path, name: &str, body: &str) -> Project {
        let folder = root.join(name);
        fs::create_dir_all(&folder).unwrap();
        let todo = folder.join("TODO.md");
        let text = format!(
            "<!-- TEST FIXTURE: invented data, not a real task list -->\n\
             <!-- todo-format: 3 -->\n# {name}\n\n## Now\n\n{body}"
        );
        fs::write(&todo, text).unwrap();
        Project {
            name: name.to_string(),
            path: todo.display().to_string(),
            added: "2026-11-01T10:00:00+01:00".to_string(),
        }
    }

    fn shown_of(row: &IndexProject) -> &Shown {
        row.shown().unwrap()
    }

    #[test]
    fn projects_with_the_newest_change_come_first_and_files_keep_the_register_order() {
        let tmp = TempDir::new().unwrap();
        let garden = project(
            tmp.path(),
            "Garden",
            &task("T-001", "Sow the beans", "done", "2026-11-10", "done"),
        );
        let recipes = project(
            tmp.path(),
            "Recipes",
            &task(
                "T-001",
                "Write the soup page",
                "open",
                "2026-11-18",
                "added",
            ),
        );

        let page = build_index(&[garden, recipes], now());

        let order: Vec<(&str, &str)> = page
            .projects
            .iter()
            .map(|row| (row.name.as_str(), row.file.as_str()))
            .collect();
        assert_eq!(
            order,
            [("Recipes", "project-2.html"), ("Garden", "project-1.html")]
        );
        assert_eq!(
            shown_of(&page.projects[0]).last_change,
            Some(day("2026-11-18"))
        );
        assert_eq!(
            shown_of(&page.projects[1]).last_change,
            Some(day("2026-11-10"))
        );
    }

    #[test]
    fn a_project_whose_file_is_missing_comes_last_with_its_problem() {
        let tmp = TempDir::new().unwrap();
        let gone = Project {
            name: "Old website".to_string(),
            path: tmp
                .path()
                .join("Old website")
                .join("TODO.md")
                .display()
                .to_string(),
            added: "2026-11-01T10:00:00+01:00".to_string(),
        };
        let garden = project(
            tmp.path(),
            "Garden",
            &task("T-001", "Sow the beans", "open", "2026-11-10", "added"),
        );

        let page = build_index(&[gone, garden], now());

        let last = page.projects.last().unwrap();
        assert_eq!(last.name, "Old website");
        assert_eq!(last.file, "project-1.html");
        assert!(last.warnings.is_empty());
        assert!(matches!(
            &last.content,
            IndexContent::Problem(problem) if problem.code == ErrorCode::NoFile
        ));
        assert_eq!(page.projects[0].name, "Garden");
        assert!(page.projects[0].shown().is_some());
    }

    #[test]
    fn done_last_week_counts_the_tasks_done_in_the_seven_days_only() {
        let tmp = TempDir::new().unwrap();
        let body = format!(
            "{}{}",
            task("T-001", "Sow the beans", "done", "2026-12-23", "done"),
            task("T-002", "Water the beans", "done", "2026-12-15", "done"),
        );
        let garden = project(tmp.path(), "Garden", &body);

        let page = build_index(&[garden], now());

        assert_eq!(shown_of(&page.projects[0]).done_last_week, 1);
    }

    #[test]
    fn an_open_question_is_in_needs() {
        let tmp = TempDir::new().unwrap();
        let body = "### T-001 · Which soil suits the beans?\n- status: open\n- owner: —\n\
                    - type: question\n- note (2026-12-20, planner): added\n\n";
        let garden = project(tmp.path(), "Garden", body);

        let page = build_index(&[garden], now());

        let shown = shown_of(&page.projects[0]);
        assert_eq!(shown.needs.len(), 1);
        assert!(matches!(
            &shown.needs[0],
            Need::Question { title, .. } if title == "Which soil suits the beans?"
        ));
    }
}
