//! CLI tests for the parts of the page of `todo report --html`: the archive, the texts, the script, the
//! stylesheet and the chains (T-092, T-214; R-REPORT-1). Every fixture is invented.

mod common;
#[path = "support/report.rs"]
mod report_support;

use common::{setup_proj, stderr_text};
use report_support::{FIXTURE_MARKER, default_html, fixture_report, in_order, report, section};
use tempfile::TempDir;

#[test]
fn the_archive_has_a_toggle_and_a_movable_tree() {
    let tmp = TempDir::new().unwrap();
    let (_work, html) = fixture_report(&tmp);
    let html = lf(&html);
    // With an archive, All work holds the toggle of R-REPORT-6, not pressed, after Cancelled and
    // before the expand and collapse buttons.
    let all = section(&html, "All work");
    in_order(
        all,
        &[
            "<button data-f=\"drop\" aria-pressed=\"false\">Cancelled</button>",
            "<button id=\"arch\" type=\"button\" aria-pressed=\"false\">Include archive</button>",
            "<span class=\"sp\"></span>",
        ],
    );
    // Earlier work is the closed fold under More, and its tree carries the id and the label that the
    // script moves into All work.
    let more = &html[html.find("<h2>More</h2>").unwrap()..];
    assert!(more.contains("<details class=\"fold\" id=\"earlier\"><summary>Earlier work ("));
    assert!(more.contains(
        "<div class=\"tree\" id=\"arch-tree\">\n<p class=\"arch-label\">From the archive</p>\n"
    ));
    assert!(html.contains("Include archive"));

    // Without an archive there is neither the toggle nor the closed part to move.
    let tmp = TempDir::new().unwrap();
    let body = format!(
        "{FIXTURE_MARKER}<!-- todo-format: 2 -->\n# Plain check\n\n## Now\n\n\
### T-001 · Open task\n- status: open\n- owner: —\n"
    );
    let (home, work, _todo) = setup_proj(&tmp, &body);
    assert_eq!(report(&home, &work, &[]).status.code(), Some(0));
    let html = default_html(&work);
    assert!(!html.contains("id=\"arch\""));
    assert!(!html.contains("Include archive</button>"));
    assert!(!html.contains("id=\"earlier\""));
    assert!(!html.contains("id=\"arch-tree\""));
}

#[test]
fn the_script_moves_the_archive_into_all_work() {
    let tmp = TempDir::new().unwrap();
    let (_work, html) = fixture_report(&tmp);
    let html = lf(&html);
    // The page's own script is the only script element, so the script is the text between its tags.
    let start = html.find("<script>").unwrap() + "<script>".len();
    let end = html.find("</script>").unwrap();
    let script = &html[start..end];
    for text in [
        "todo-report-archive",
        "arch-tree",
        "overall-all",
        "function setArchive",
    ] {
        assert!(
            script.contains(text),
            "{text} is missing from the script: {script}"
        );
    }
}

#[test]
fn text_from_the_task_list_is_escaped() {
    let body = format!(
        "{FIXTURE_MARKER}<!-- todo-format: 2 -->\n# Harbour <i>lights</i>\n\n## Now\n\n\
### T-001 · <script>alert(\"x\")</script>\n\
- status: open\n\
- owner: —\n\
- priority: P1 · area: <b>ui</b>\n\n\
### T-002 · <i>Milestone</i>\n\
- status: blocked\n\
- owner: —\n\
- priority: P1 · type: milestone\n\
- goal: <img src=x onerror=alert(1)> & more\n\
- note (2026-11-18, bob): blocked — <img src=x onerror=alert(1)> & more\n"
    );
    let tmp = TempDir::new().unwrap();
    let (home, work, _todo) = setup_proj(&tmp, &body);
    let out = report(&home, &work, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    let html = default_html(&work);

    assert!(html.contains("&lt;script&gt;alert(&quot;x&quot;)&lt;/script&gt;"));
    assert!(html.contains("&lt;img src=x onerror=alert(1)&gt; &amp; more"));
    assert!(html.contains("Harbour &lt;i&gt;lights&lt;/i&gt;"));
    // The area of the open task is shown in its technical details, escaped.
    assert!(html.contains("<dt>Area</dt><dd>&lt;b&gt;ui&lt;/b&gt;</dd>"));
    // The page's own script is the only script element; the one in the title is escaped above.
    assert_eq!(html.matches("<script").count(), 1);
    assert!(!html.contains("<script>alert"));
    assert!(!html.contains("<img"));
    assert!(!html.contains("<i>"));
    assert!(!html.contains("<b>ui</b>"));
}

#[test]
fn ideas_show_text_between_backticks_as_code() {
    let body = format!(
        "{FIXTURE_MARKER}<!-- todo-format: 3 -->\n# Title\n\n## Ideas\n\n\
### T-001 · Try `todo add --template bug`\n\
- status: open\n\
- owner: —\n\
- type: idea\n"
    );
    let tmp = TempDir::new().unwrap();
    let (home, work, _todo) = setup_proj(&tmp, &body);
    let out = report(&home, &work, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    let html = default_html(&work);

    assert!(html.contains("<code>todo add --template bug</code>"));
    assert!(!html.contains("`todo add --template bug`"));
}

#[test]
fn page_loads_nothing_from_the_network_and_its_buttons_are_hidden_without_js() {
    let tmp = TempDir::new().unwrap();
    let (_work, html) = fixture_report(&tmp);

    for banned in [
        "<link",
        "<img",
        "<iframe",
        "<object",
        "<embed",
        "<form",
        "<input",
        "<select",
        "<textarea",
        "@import",
        "url(",
        "src=",
        "http://",
        "https://",
    ] {
        assert!(!html.contains(banned), "the page contains {banned:?}");
    }
    assert!(html.starts_with("<!doctype html>"));
    assert!(html.contains("<style>"));
    // The buttons are there, and the stylesheet hides them until the page has the class `js`.
    assert!(html.contains("<div class=\"controls\">"));
    assert!(html.contains(".page:not(.js) .controls{display:none}"));
}

/// The page with its line endings as LF, so that the checks below read the same on every checkout.
fn lf(html: &str) -> String {
    html.replace("\r\n", "\n")
}

#[test]
fn the_page_has_one_inline_script_that_names_no_address_and_makes_no_network_call() {
    let tmp = TempDir::new().unwrap();
    let (_work, html) = fixture_report(&tmp);
    let html = lf(&html);
    assert_eq!(html.matches("<script").count(), 1, "one script element");
    assert_eq!(html.matches("</script>").count(), 1, "one closing tag");

    let open = "<script>\n";
    let start = html.find(open).unwrap() + open.len();
    let end = html.find("</script>").unwrap();
    let script = &html[start..end];
    for banned in [
        "http",
        "//",
        "fetch",
        "XMLHttpRequest",
        "import",
        "WebSocket",
        "sendBeacon",
        "eval(",
        "document.write",
    ] {
        assert!(!script.contains(banned), "the script contains {banned:?}");
    }
    // The first thing the script does is to mark the page as scripted, so the buttons appear.
    let marked = script.find("page.classList.add('js')").unwrap();
    assert!(script.find("addEventListener").unwrap() > marked);
    // Both choices are remembered under their keys, and every storage call is inside a try block.
    assert!(script.contains("'todo-report-theme'"));
    assert!(script.contains("'todo-report-cb'"));
    assert_eq!(script.matches("window.localStorage.").count(), 2);
    assert!(script.contains("try {\n      return window.localStorage.getItem(key);"));
    assert!(script.contains("try {\n      window.localStorage.setItem(key, value);"));
    // Without a choice the mode follows the system setting.
    assert!(script.contains("(prefers-color-scheme: dark)"));
}

#[test]
fn the_view_and_mode_buttons_are_in_order_and_left_out_when_printed() {
    let tmp = TempDir::new().unwrap();
    let (_work, html) = fixture_report(&tmp);
    let html = lf(&html);
    in_order(
        &html,
        &[
            "<button id=\"theme\" type=\"button\">Dark mode</button>",
            "<button id=\"cb\" type=\"button\" aria-pressed=\"false\"",
            "<button data-f=\"all\" aria-pressed=\"true\">Everything</button>",
            "<button data-f=\"left\" aria-pressed=\"false\">Still to do</button>",
            "<button data-f=\"done\" aria-pressed=\"false\">Done</button>",
            "<button data-f=\"drop\" aria-pressed=\"false\">Cancelled</button>",
            "<button id=\"exp\" type=\"button\">Expand all</button>",
            "<button id=\"col\" type=\"button\">Collapse all</button>",
            "<div id=\"tree\">",
        ],
    );
    assert!(html.contains("Colour-blind colours</button>"));
    assert!(html.contains("@media print{ .controls{display:none}"));
}

#[test]
fn the_colours_the_layout_and_the_print_rules_are_in_the_stylesheet() {
    let tmp = TempDir::new().unwrap();
    let (_work, html) = fixture_report(&tmp);
    // Light values of R-REPORT-6, the dark set for the system setting and for the chosen mode.
    assert!(html.contains("--c-wait:#b07800"));
    assert!(html.contains("--c-todo:#80868e"));
    assert!(html.contains("@media (prefers-color-scheme: dark)"));
    assert!(html.contains(".page:not([data-theme]){"));
    assert!(html.contains(".page[data-theme=\"dark\"]{"));
    assert!(html.contains(".page[data-cb=\"on\"]{"));
    // One column of at most 820 px, narrow windows and print.
    assert!(html.contains("max-width:820px"));
    assert!(html.contains("@media (max-width:560px)"));
    assert!(html.contains("@media print"));
    // The state classes of the milestone rows and of a stale claim.
    for class in [
        ".st-prog{",
        ".st-none{",
        ".st-done{",
        ".st-drop{",
        ".stale{",
    ] {
        assert!(html.contains(class), "{class}");
    }
    // The mockup's host fallbacks and its banner are not in the page.
    assert!(!html.contains("var(--background"));
    assert!(!html.contains("mockflag"));
}

#[test]
fn an_empty_list_says_what_is_missing_in_words() {
    let body = format!("{FIXTURE_MARKER}<!-- todo-format: 2 -->\n# Empty list\n");
    let tmp = TempDir::new().unwrap();
    let (home, work, _todo) = setup_proj(&tmp, &body);
    let out = report(&home, &work, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    let html = default_html(&work);
    assert!(html.contains("<h1>Empty list</h1>"));
    assert!(html.contains("<p class=\"big\">0 of 0 tasks done</p>"));
    assert!(html.contains("Nothing needs you."));
    assert!(html.contains("Nothing changed in the last 7 days."));
    assert!(html.contains("No tasks or milestones in TODO.md yet."));
    assert!(!html.contains("Ideas ("));
    assert!(!html.contains("<summary>Earlier work"));
    assert!(html.contains("Every task at or below the target level has its detail."));
    assert!(html.contains("Nothing given back."));
}

/// The `li.item` of the task `id` in `html`, from its opening tag to its closing `</li>`. The closing
/// tag of an entry is followed by a newline; the notes inside it are not.
fn item_of(html: &str, id: &str) -> String {
    let needle = format!("<span class=\"id\">{id}</span>");
    let at = html
        .find(&needle)
        .unwrap_or_else(|| panic!("no task {id:?}"));
    let start = html[..at].rfind("<li class=\"item").unwrap();
    let end = html[at..].find("</li>\n").unwrap() + at + "</li>\n".len();
    html[start..end].to_string()
}

/// The parts of the page's template `chain-steps`, in position order, as written: the text between
/// its first `<div>` and its last `</div>`, split at each `</div><div>`.
fn template_items(html: &str) -> Vec<&str> {
    let open = "<template id=\"chain-steps\"><div>";
    let start = html.find(open).unwrap() + open.len();
    let end = html[start..].find("</div></template>").unwrap() + start;
    html[start..end].split("</div><div>").collect()
}

/// The value of the attribute `name` of the first element in `html` that has it, as written, without
/// its quotes.
fn attribute_of<'a>(html: &'a str, name: &str) -> &'a str {
    let open = format!(" {name}=\"");
    let start = html.find(&open).unwrap() + open.len();
    let end = html[start..].find('"').unwrap() + start;
    &html[start..end]
}

#[test]
fn a_task_with_dependencies_shows_its_chain() {
    let tmp = TempDir::new().unwrap();
    let (_work, html) = fixture_report(&tmp);

    // T-005 waits for T-004 (`depends: T-004` in the fixture): its details end with the chain part,
    // after the technical details and before the end of the entry. The part holds the positions of
    // its lines, and the sentence that shows without scripts names the entry it waits for.
    let item = item_of(&html, "T-005");
    in_order(
        &item,
        &[
            "<details class=\"tech\">",
            "<details class=\"chain\" data-b=\"",
            "<summary>Show chain</summary>",
            "The full chain needs scripts. Waits for: <span class=\"cid\">T-004</span>.",
            "</details>\n</div></details></li>\n",
        ],
    );
    assert!(!item.contains("<p class=\"chain-line\">"), "{item}");

    // The script draws the lines from the positions: each position names a part of the template.
    let steps = template_items(&html);
    let lines: Vec<Vec<&str>> = attribute_of(&item, "data-b")
        .split(';')
        .map(|line| {
            line.split(',')
                .map(|pos| steps[pos.parse::<usize>().unwrap()])
                .collect()
        })
        .collect();
    assert!(
        lines.iter().any(|parts| {
            parts
                .iter()
                .any(|part| part.contains("<span class=\"cid\">T-004</span>"))
                && parts.last() == Some(&"<b>this task</b>")
        }),
        "{lines:?}"
    );

    // T-016 has no `depends` and nothing waits for it, so it has no chain.
    let plain = item_of(&html, "T-016");
    assert!(!plain.contains("class=\"chain\""), "{plain}");
}

#[test]
fn the_page_writes_the_parts_of_the_chains_once_in_a_template() {
    let tmp = TempDir::new().unwrap();
    let (_work, html) = fixture_report(&tmp);
    assert_eq!(html.matches("<template id=\"chain-steps\">").count(), 1);

    // The template starts with "this task" and the ellipsis, and it is written after the last `</div>`
    // of the page and right before the script (R-REPORT-7).
    let start = html.find("<template id=\"chain-steps\">").unwrap();
    assert!(
        html[start..].starts_with(
            "<template id=\"chain-steps\"><div><b>this task</b></div><div>\u{2026}</div>"
        ),
        "{}",
        &html[start..start + 120]
    );
    assert!(html[..start].ends_with("</div>\n"));
    let end = html.find("</template>\n").unwrap();
    assert!(html[end..].starts_with("</template>\n<script>\n"));

    // T-005 waits for T-004, so the part of T-004 is in the template once, and nowhere else in it.
    let template = &html[start..end];
    assert_eq!(
        template.matches("<span class=\"cid\">T-004</span>").count(),
        1,
        "{template}"
    );
}

#[test]
fn the_script_draws_a_chain_when_it_is_opened() {
    let tmp = TempDir::new().unwrap();
    let (_work, html) = fixture_report(&tmp);
    let html = lf(&html);
    // The page's only script is the text between its tags.
    let open = "<script>\n";
    let start = html.find(open).unwrap() + open.len();
    let end = html.find("</script>").unwrap();
    let script = &html[start..end];
    for text in [
        "getElementById('chain-steps')",
        "addEventListener('toggle'",
        "data-drawn",
        ".chain-noscript",
    ] {
        assert!(script.contains(text), "{text} is missing from the script");
    }
}

#[test]
fn a_page_with_many_dependencies_writes_each_step_once() {
    // Sixty tasks, each waiting for the two before it: the paths through them grow very fast, and
    // every chain holds the same steps many times (R-REPORT-7).
    let tmp = TempDir::new().unwrap();
    let mut body = format!("{FIXTURE_MARKER}<!-- todo-format: 2 -->\n# Ladder\n\n## Now\n\n");
    for k in 1..=60 {
        body.push_str(&format!(
            "### T-{k:03} · Rung {k:03} of the ladder\n- status: open\n- owner: —\n"
        ));
        if k == 2 {
            body.push_str("- depends: T-001\n");
        } else if k >= 3 {
            body.push_str(&format!("- depends: T-{:03}, T-{:03}\n", k - 1, k - 2));
        }
    }
    let (home, work, _todo) = setup_proj(&tmp, &body);
    let out = report(&home, &work, &[]);
    assert_eq!(out.status.code(), Some(0), "{}", stderr_text(&out));
    let html = default_html(&work);

    // Each step is written once for the whole page, not once per path, so the page stays small.
    assert!(
        html.len() < 250_000,
        "the page is {} bytes, not under 250,000",
        html.len()
    );

    // The title of one task is in the tree, once in the template of steps, and once in the
    // "Depends" line of each of the two tasks that wait for it (T-031 and T-032): four at most.
    let title = "Rung 030 of the ladder";
    let count = html.matches(title).count();
    assert!(
        count <= 4,
        "{title:?} is on the page {count} times, not at most four"
    );

    // T-030 has more paths before it than a chain shows: 10 lines, and a count of the rest.
    let item = item_of(&html, "T-030");
    let before = attribute_of(&item, "data-b");
    assert_eq!(before.split(';').count(), 10, "{before}");
    let steps = template_items(&html);
    let more = steps[attribute_of(&item, "data-bm").parse::<usize>().unwrap()];
    assert!(more.contains("and more than 100 more paths"), "{more}");
}
