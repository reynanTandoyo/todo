//! The all-projects page as HTML (R-REPORT-2): the header, Needs you, and one box per project, in the
//! markup and classes of `docs/report-all-mockup.html`. [`render`] writes the page. Its own rules are
//! [`STYLE`], after the stylesheet of the project page, and the script of the project page is copied
//! in as well (R-REPORT-6). Every text from a project is escaped or shown as code.

use std::fmt::Write as _;

use chrono::NaiveDate;

use super::{IndexContent, IndexPage, IndexProject, Shown};
use crate::report::html::escape;
use crate::report::page::entry::State;
use crate::report::page::html::{SCRIPT, STYLE as PAGE_STYLE, push_bar, push_need};
use crate::report::page::needs;
use crate::report::page::text::inline_code;
use crate::report::page::tree_html::date_short;

/// The rules only the all-projects page needs (`style.css`, R-REPORT-2).
const STYLE: &str = include_str!("style.css");

/// Writes the whole all-projects page (R-REPORT-2): one document with both stylesheets and the
/// script inline. `folder` is the name of the folder with the project pages, beside this page.
#[must_use]
pub fn render(page: &IndexPage, folder: &str) -> String {
    let mut h = String::with_capacity(16 * 1024);
    let _ = write!(
        h,
        "<!doctype html>\n<html lang=\"en\">\n<head>\n\
<meta charset=\"utf-8\">\n\
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
<title>All projects \u{2014} status</title>\n\
<style>\n{PAGE_STYLE}{STYLE}</style>\n\
</head>\n<body>\n<div class=\"page\">\n"
    );
    push_header(&mut h, page);
    if page.projects.is_empty() {
        h.push_str(
            "<p class=\"muted\">No project is registered yet. A project is listed here once an agent has registered its folder: ask an agent working in that folder to register the project, then build this page again.</p>\n",
        );
    } else {
        push_needs(&mut h, page, folder);
        push_projects(&mut h, page, folder);
    }
    h.push_str("</div>\n<script>\n");
    h.push_str(SCRIPT);
    h.push_str("</script>\n</body>\n</html>\n");
    h
}

/// The title, the time of the status with the number of projects, and the two buttons that change
/// the mode and the colours (R-REPORT-6).
fn push_header(h: &mut String, page: &IndexPage) {
    let projects = page.projects.len();
    let noun = if projects == 1 { "project" } else { "projects" };
    let _ = writeln!(
        h,
        "<header class=\"head\"><div class=\"grow\">\n<h1>All projects</h1>\n\
<p class=\"asof muted\">Status as of {} \u{00B7} {projects} {noun}</p>\n\
</div>\n<div class=\"controls\">\n\
<button id=\"theme\" type=\"button\">Dark mode</button>\n\
<button id=\"cb\" type=\"button\" aria-pressed=\"false\" title=\"Colours that stay apart with red-green colour blindness\">Colour-blind colours</button>\n\
</div>\n</header>",
        escape(&page.as_of)
    );
}

/// Needs you (R-REPORT-2): the heading with the rows of all projects, then one group per project
/// that has rows, in the order of the page, or the words for an empty part.
fn push_needs(h: &mut String, page: &IndexPage, folder: &str) {
    let rows: usize = page
        .projects
        .iter()
        .filter_map(IndexProject::shown)
        .map(|shown| shown.needs.len())
        .sum();
    let _ = writeln!(h, "<h2>Needs you ({rows})</h2>");
    if rows == 0 {
        let _ = writeln!(h, "<p class=\"muted\">{}</p>", escape(needs::EMPTY));
        return;
    }
    h.push_str("<div class=\"box attn\">\n");
    for project in &page.projects {
        let Some(shown) = project.shown() else {
            continue;
        };
        if shown.needs.is_empty() {
            continue;
        }
        let _ = writeln!(
            h,
            "<div class=\"need-group\"><h3>{}</h3>",
            link(project, folder)
        );
        for need in &shown.needs {
            push_need(h, need, page.today);
        }
        h.push_str("</div>\n");
    }
    h.push_str("</div>\n");
}

/// Projects (R-REPORT-2): one box per project, in the order of the page; a project that cannot be
/// shown gets its box with the problem and no link.
fn push_projects(h: &mut String, page: &IndexPage, folder: &str) {
    h.push_str("<h2>Projects</h2>\n<ul class=\"projects\">\n");
    for project in &page.projects {
        match &project.content {
            IndexContent::Shown(shown) => {
                push_project(h, project, shown, page.today, folder);
            }
            IndexContent::Problem(problem) => push_problem(h, project, &problem.message),
        }
    }
    h.push_str("</ul>\n");
}

/// One box of Projects: the name as a link, the last change, the description, the bar and the facts.
fn push_project(
    h: &mut String,
    project: &IndexProject,
    shown: &Shown,
    today: NaiveDate,
    folder: &str,
) {
    let _ = write!(
        h,
        "<li class=\"project\"><div class=\"top\"><span class=\"name\">{}</span>",
        link(project, folder)
    );
    if let Some(date) = shown.last_change {
        let _ = write!(
            h,
            "<span class=\"last\">Last change {}</span>",
            date_short(date, today)
        );
    }
    h.push_str("</div>\n");
    if let Some(description) = &shown.description {
        let _ = writeln!(h, "<p class=\"desc\">{}</p>", inline_code(description));
    }
    push_bar(h, &shown.counts);
    h.push_str("<p class=\"facts\">");
    push_facts(h, shown);
    h.push_str("</p></li>\n");
}

/// The facts of a project in words (R-REPORT-2), each in its own span with no text between them: the
/// done count, the states that have tasks, the done count of the last 7 days, and the needs.
fn push_facts(h: &mut String, shown: &Shown) {
    let counts = &shown.counts;
    let _ = write!(
        h,
        "<span><b>{} of {}</b> tasks done</span>",
        counts.done,
        counts.total_counted()
    );
    let states = [
        (State::InProgress, counts.in_progress),
        (State::Waiting, counts.waiting),
        (State::ToDo, counts.to_do),
        (State::Cancelled, counts.cancelled),
    ];
    for (state, count) in states {
        if count != 0 {
            let _ = write!(
                h,
                "<span><span class=\"mark {}\">{}</span>{count} {}</span>",
                state.class(),
                state.mark(),
                state.word()
            );
        }
    }
    let week = shown.done_last_week;
    if week == 0 {
        h.push_str("<span class=\"muted\">Nothing done in the last 7 days</span>");
    } else {
        let _ = write!(
            h,
            "<span class=\"muted\">{week} done in the last 7 days</span>"
        );
    }
    let needs = shown.needs.len();
    if needs == 1 {
        h.push_str("<span class=\"needs\">1 thing needs you</span>");
    } else if needs > 1 {
        let _ = write!(h, "<span class=\"needs\">{needs} things need you</span>");
    }
}

/// A project that cannot be shown (R-REPORT-2): its name without a link, and the reason and the path
/// of its task list.
fn push_problem(h: &mut String, project: &IndexProject, message: &str) {
    let _ = writeln!(
        h,
        "<li class=\"project problem\"><div class=\"top\"><span class=\"name\">{}</span></div>\n\
<p class=\"desc\">This project cannot be shown: {} ({})</p></li>",
        escape(&project.name),
        escape(message),
        escape(&project.path)
    );
}

/// The name of a project as a link to its own page, which lies beside this page in `folder`
/// (R-REPORT-2): the folder percent-encoded, then the file of the project's page.
fn link(project: &IndexProject, folder: &str) -> String {
    let href = format!("{}/{}", percent_encode(folder), project.file);
    format!(
        "<a href=\"{}\">{}</a>",
        escape(&href),
        escape(&project.name)
    )
}

/// The text with every UTF-8 byte that is not an ASCII letter, a digit or one of `- _ . ~` written as
/// `%XX` in upper-case hex, so `Tâche` becomes `T%C3%A2che`.
fn percent_encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;
    use crate::register::overview::ProblemJson;
    use crate::report::page::needs::Need;
    use crate::report::page::tree::Counts;

    /// The folder of the project pages in the tests.
    const FOLDER: &str = "Alle Projekte-pages";

    fn day(text: &str) -> NaiveDate {
        NaiveDate::parse_from_str(text, "%Y-%m-%d").unwrap()
    }

    fn counts(
        done: usize,
        in_progress: usize,
        waiting: usize,
        to_do: usize,
        cancelled: usize,
    ) -> Counts {
        Counts {
            done,
            in_progress,
            waiting,
            to_do,
            cancelled,
        }
    }

    fn question(title: &str) -> Need {
        Need::Question {
            title: title.to_string(),
            asked: None,
            about: None,
            waiting: Vec::new(),
        }
    }

    /// An invented project that can be shown, with `needs` and no description.
    fn shown(counts: Counts, needs: Vec<Need>) -> Shown {
        Shown {
            description: None,
            counts,
            needs,
            done_last_week: 0,
            last_change: None,
            html: String::new(),
        }
    }

    fn row(name: &str, file: &str, content: IndexContent) -> IndexProject {
        IndexProject {
            name: name.to_string(),
            path: format!("C:\\Work\\{name}\\TODO.md"),
            file: file.to_string(),
            content,
            warnings: Vec::new(),
        }
    }

    fn page(projects: Vec<IndexProject>) -> IndexPage {
        IndexPage {
            as_of: "25 Dec 2026, 10:15".to_string(),
            today: day("2026-12-25"),
            projects,
        }
    }

    #[test]
    fn an_empty_page_has_the_sentence_and_neither_part() {
        let html = render(&page(Vec::new()), FOLDER);

        assert!(html.contains(
            "<p class=\"muted\">No project is registered yet. A project is listed here once an agent has registered its folder: ask an agent working in that folder to register the project, then build this page again.</p>"
        ));
        assert!(!html.contains("<ul"));
        assert!(!html.contains("<h2>Needs you"));
        assert!(!html.contains("<h2>Projects</h2>"));
    }

    #[test]
    fn a_shown_project_and_a_problem_come_in_the_order_of_the_page() {
        let mut garden = shown(counts(1, 0, 0, 1, 0), Vec::new());
        garden.last_change = Some(day("2026-12-24"));
        let garden = row(
            "Garden",
            "project-1.html",
            IndexContent::Shown(Box::new(garden)),
        );
        let gone = row(
            "Old website",
            "project-2.html",
            IndexContent::Problem(ProblemJson {
                code: ErrorCode::NoFile,
                message: "its task list is no longer there".to_string(),
            }),
        );

        let html = render(&page(vec![garden, gone]), FOLDER);

        let header = html.find("<header").unwrap();
        let needs = html.find("<h2>Needs you (0)</h2>").unwrap();
        let projects = html.find("<h2>Projects</h2>").unwrap();
        assert!(header < needs && needs < projects);
        assert!(html.contains("Status as of 25 Dec 2026, 10:15 \u{00B7} 2 projects"));
        assert!(html.contains("<a href=\"Alle%20Projekte-pages/project-1.html\">Garden</a>"));
        let problem = &html[html.find("<li class=\"project problem\">").unwrap()..];
        let problem = &problem[..problem.find("</li>").unwrap()];
        assert!(!problem.contains("<a"));
        assert!(
            problem.contains("This project cannot be shown: its task list is no longer there (")
        );
    }

    #[test]
    fn a_name_is_escaped() {
        let injected = row(
            "<b>x</b>",
            "project-1.html",
            IndexContent::Shown(Box::new(shown(counts(0, 0, 0, 0, 0), Vec::new()))),
        );

        let html = render(&page(vec![injected]), FOLDER);

        assert!(html.contains("&lt;b&gt;x&lt;/b&gt;"));
        assert!(!html.contains("<b>x</b>"));
    }

    #[test]
    fn percent_encode_keeps_the_safe_bytes_and_encodes_the_rest() {
        assert_eq!(
            percent_encode("Alle Projekte-pages"),
            "Alle%20Projekte-pages"
        );
        assert_eq!(percent_encode("Tâche"), "T%C3%A2che");
    }

    #[test]
    fn the_needs_count_is_written_in_words() {
        let one = row(
            "Garden",
            "project-1.html",
            IndexContent::Shown(Box::new(shown(
                counts(0, 0, 0, 1, 0),
                vec![question("Which soil?")],
            ))),
        );
        let html = render(&page(vec![one]), FOLDER);
        assert!(html.contains("1 thing needs you"));
        assert!(html.contains("<h2>Needs you (1)</h2>"));

        let two = row(
            "Garden",
            "project-1.html",
            IndexContent::Shown(Box::new(shown(
                counts(0, 0, 0, 1, 0),
                vec![question("Which soil?"), question("Which seeds?")],
            ))),
        );
        let html = render(&page(vec![two]), FOLDER);
        assert!(html.contains("2 things need you"));
    }
}
