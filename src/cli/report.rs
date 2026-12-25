//! `todo report --html` command: one read-only HTML page for people, for the current project or for
//! every registered project with `--all` (T-092, T-094; R-REPORT-1, R-REPORT-2, R-LOCK-5).

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;

use clap::Args as ClapArgs;
use serde::Serialize;

use crate::atomic::atomic_write_bytes;
use crate::cli::{CommandKind, CommandMeta, Context, load_read};
use crate::error::{ErrorCode, Result, TodoError};
use crate::find::fs_path;
use crate::lock::current_time;
use crate::output::Output;
use crate::register::{read_register, register_path};
use crate::report::index::IndexPage;
use crate::state::StateDir;

/// The file the page is written to by default, in the state folder (`docs/requirements.md` §7).
const DEFAULT_FILE: &str = "report.html";

/// The file `--all` writes by default, next to the project register (R-REPORT-2).
const DEFAULT_ALL_FILE: &str = "report-all.html";

/// Metadata for the `report` command.
pub const META: CommandMeta = CommandMeta {
    name: "report",
    summary: "Write one HTML page for people: what is done, cancelled, still to do, and what needs you",
    kind: CommandKind::Read,
    details: "Writes one self-contained HTML page for people; `--html` is required, as the page is the only report so far. The page for one project shows, top to bottom: the header with its title, its description and the time of the status, and two buttons, for light or dark mode and for colour-blind colours; the overall line, with the count of tasks done and a bar by state; Needs you (open questions, tasks given back and work without activity); Last 7 days; All work, one tree of milestones and tasks in which done and cancelled entries stay in place, with the buttons Everything, Still to do, Done and Cancelled, and Expand all and Collapse all above it; and More, with the closed parts for the ideas, the earlier work in TODO-archive.md, and For the planner (the levels, the waves and the tasks that still need detail). A click on an entry opens its summary or why, its result and its technical details. Every milestone row starts with a badge M and the milestone's ID, so milestones stand out from tasks. When the project has an archive, the button Include archive adds the archive's tree to All work below the tree of TODO.md and counts its tasks in the overall line; pressed again, it takes them out. A task's details end with a closed part Show chain, which lists the paths of tasks it waits for and of tasks that wait for it, when it has any; each step is written once for the page and the script draws the chain when it is opened, and without scripts the part names the tasks it waits for and the tasks that wait for it. A view button that matches no entry shows one line in words instead of a blank list: `Nothing still to do.`, `Nothing done yet.` or `Nothing cancelled.`. The view buttons and the two colour buttons only change what the page shows, through one small inline script that loads nothing from the network; without the script the page still shows every entry, and the buttons are hidden. Nothing on the page changes TODO.md. The page takes no lock and is written only when asked. The default file is report.html in the state folder, so git never sees it; `--out <path>` writes elsewhere. `--all` writes one page for every project in the project register instead of the current one: Needs you for all projects, then one box per project, the one changed last first, with its bar, its counts, what was done in the last 7 days and the date of its last change. Each project's name links to its own page, which is written into a folder named after the page (report-all-pages). It reads the register and each registered TODO.md and archive, never searches folders, works from any folder and writes nothing in the projects; a project that is gone, cannot be parsed or needs a newer todo shows its problem. Its default file is report-all.html next to the register. `--open` opens the page with the system's default program for HTML files. Text output is the path; `--json` returns the path, the size in bytes and whether the page was opened.",
    examples: &[
        "todo report --html",
        "todo report --html --open",
        "todo report --html --out \"$env:USERPROFILE\\Desktop\\tasks.html\"",
        "todo report --html --all",
        "todo report --html --all --out \"$env:USERPROFILE\\Desktop\\Alle Projekte.html\"",
        "todo report --html --json",
    ],
};

/// Arguments for `todo report`.
#[derive(Debug, ClapArgs)]
pub struct Args {
    /// Write the HTML page. Required: the page is the only report so far.
    #[arg(long)]
    pub html: bool,

    /// Write one page for every registered project (`todo project list`) instead of the current one.
    #[arg(long)]
    pub all: bool,

    /// Write the page to this file instead of `report.html` in the state folder (with `--all`,
    /// `report-all.html` next to the project register).
    #[arg(long, value_name = "PATH")]
    pub out: Option<PathBuf>,

    /// Open the page afterwards with the system's default program for HTML files.
    #[arg(long)]
    pub open: bool,
}

#[derive(Serialize)]
struct ReportJson {
    path: String,
    bytes: usize,
    opened: bool,
    /// With --all: the folder with the page of each project, null when no project is shown (R-REPORT-2); left out for the page of one project.
    #[serde(skip_serializing_if = "Option::is_none")]
    pages_folder: Option<Option<String>>,
}

/// Runs `todo report --html`, or `todo report --html --all`.
pub fn run(args: Args, ctx: &Context, out: &mut Output) -> Result<()> {
    run_with_opener(args, ctx, out, &open_with_default_program)
}

/// The body of [`run`], with the function that opens the page passed in, so that tests can check
/// the `--open` handling without starting a program.
fn run_with_opener(
    args: Args,
    ctx: &Context,
    out: &mut Output,
    opener: &dyn Fn(&Path) -> io::Result<()>,
) -> Result<()> {
    if !args.html {
        return Err(TodoError::new(
            ErrorCode::Usage,
            "report needs --html: the HTML page is the only report so far",
        ));
    }
    if args.all {
        let register = register_path()?;
        return run_all_with_opener(&register, args, out, opener);
    }

    let (cfg, loaded) = load_read(ctx, out, false, true)?;
    let data = crate::report::page::build(
        &loaded.doc,
        loaded.archive.as_ref(),
        &cfg,
        current_time(),
        &loaded.file_label,
    );
    let html = crate::report::page::html::render(&data);

    let path = match args.out {
        Some(path) => path,
        None => {
            let state = StateDir::from_found(&loaded.found)?;
            state.ensure_created()?;
            state.path().join(DEFAULT_FILE)
        }
    };
    write_and_finish(&path, &html, args.open, out, opener, None)
}

/// `todo report --html --all`: one page for the projects in the register at `register` (R-REPORT-2).
/// It reads the register and each project's files, and writes the page of each project that can be
/// shown into a folder beside the page, then the page itself. Without `--out` the page goes to
/// `report-all.html` next to the register.
fn run_all_with_opener(
    register: &Path,
    args: Args,
    out: &mut Output,
    opener: &dyn Fn(&Path) -> io::Result<()>,
) -> Result<()> {
    let projects = read_register(register)?
        .map(|reg| reg.projects)
        .unwrap_or_default();
    let page = crate::report::index::build_index(&projects, current_time());
    for warning in page.projects.iter().flat_map(|project| &project.warnings) {
        out.warn(warning.clone());
    }

    let path = match args.out {
        Some(path) => path,
        None => default_all_path(register)?,
    };
    let stem = path
        .file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default();
    let folder_name = format!("{stem}-pages");
    let folder = path.with_file_name(&folder_name);
    let html = crate::report::index::html::render(&page, &folder_name);

    let pages_folder = write_project_pages(&page, &folder)?;
    write_and_finish(
        &path,
        &html,
        args.open,
        out,
        opener,
        Some(pages_folder.map(|folder| folder.display().to_string())),
    )
}

/// Writes the page of each project that can be shown into `folder`, and returns the folder, or `None`
/// when no project can be shown: then no folder is made. Nothing in the folder is deleted.
fn write_project_pages(page: &IndexPage, folder: &Path) -> Result<Option<PathBuf>> {
    let shown: Vec<(&String, &String)> = page
        .projects
        .iter()
        .filter_map(|project| project.shown().map(|shown| (&project.file, &shown.html)))
        .collect();
    if shown.is_empty() {
        return Ok(None);
    }
    make_pages_folder(folder)?;
    for (file, html) in shown {
        atomic_write_bytes(&folder.join(file), html.as_bytes())?;
    }
    Ok(Some(folder.to_path_buf()))
}

/// Makes the folder of the project pages. A folder that is already there is kept; a missing parent
/// folder is an error, as `create_dir` does not make it.
fn make_pages_folder(folder: &Path) -> Result<()> {
    match fs::create_dir(fs_path(folder).as_ref()) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists && fs_path(folder).is_dir() => Ok(()),
        Err(e) => Err(TodoError::new(
            ErrorCode::WriteFailed,
            format!("failed creating {}: {e}", folder.display()),
        )
        .with_file(folder.display().to_string())),
    }
}

/// The file `--all` writes by default: `report-all.html` next to the register. Its folder is made
/// when it is missing, as the folder of the register is made when a project is first added.
fn default_all_path(register: &Path) -> Result<PathBuf> {
    let path = register.with_file_name(DEFAULT_ALL_FILE);
    if let Some(folder) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(fs_path(folder).as_ref()).map_err(|e| {
            TodoError::new(
                ErrorCode::WriteFailed,
                format!("failed creating {}: {e}", folder.display()),
            )
            .with_file(folder.display().to_string())
        })?;
    }
    Ok(path)
}

/// Writes `html` to `path`, opens it when `open` is set, and reports the path (or, with `--json`,
/// the path, the size, whether it was opened and, with `--all`, the folder of the project pages).
fn write_and_finish(
    path: &Path,
    html: &str,
    open: bool,
    out: &mut Output,
    opener: &dyn Fn(&Path) -> io::Result<()>,
    pages_folder: Option<Option<String>>,
) -> Result<()> {
    atomic_write_bytes(path, html.as_bytes())?;

    let opened = if open {
        match opener(path) {
            Ok(()) => true,
            Err(err) => {
                out.warn(format!("could not open {}: {err}", path.display()));
                false
            }
        }
    } else {
        false
    };

    if out.is_json() {
        out.emit_json_ok(
            META.name,
            &ReportJson {
                path: path.display().to_string(),
                bytes: html.len(),
                opened,
                pages_folder,
            },
        );
    } else {
        out.write_line(&path.display().to_string());
    }
    Ok(())
}

/// Starts the system's default program for `path` and does not wait for it.
fn open_with_default_program(path: &Path) -> io::Result<()> {
    let (program, args) = open_command(path);
    Command::new(program).args(args).spawn().map(drop)
}

/// The program and arguments that open `path` with the system's default program for HTML files.
/// On Windows, `rundll32` opens the file without a shell, so a path with spaces or non-ASCII
/// characters is passed as one argument.
fn open_command(path: &Path) -> (OsString, Vec<OsString>) {
    let mut args = Vec::new();
    let program = if cfg!(windows) {
        args.push(OsString::from("url.dll,FileProtocolHandler"));
        "rundll32.exe"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    args.push(path.as_os_str().to_os_string());
    (OsString::from(program), args)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::io::Write;
    use std::rc::Rc;

    use tempfile::TempDir;

    use super::*;
    use crate::find::ExplicitSource;

    /// A writer that keeps what is written, so a test can read the output back.
    #[derive(Clone, Default)]
    struct Captured(Rc<RefCell<Vec<u8>>>);

    impl Write for Captured {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.borrow_mut().extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    const BODY: &str = "<!-- TEST FIXTURE: invented data, not a real task list -->\n\
<!-- todo-format: 2 -->\n\
# Lamp room\n\n\
## Now\n\n\
### T-001 · Trim the wick\n\
- status: open\n\
- owner: —\n\
- priority: P1\n";

    fn ctx_for(todo: &Path) -> Context {
        Context {
            file: Some(todo.to_path_buf()),
            file_source: Some(ExplicitSource::Flag),
            json: false,
            agent: None,
            dry_run: false,
            yes: false,
            force: false,
            no_color: true,
            session: None,
            session_arg: None,
        }
    }

    fn args(html: bool, out: Option<PathBuf>, open: bool) -> Args {
        Args {
            html,
            all: false,
            out,
            open,
        }
    }

    fn all_args(out: Option<PathBuf>, open: bool) -> Args {
        Args {
            html: true,
            all: true,
            out,
            open,
        }
    }

    /// A project folder with `TODO.md` holding [`BODY`]; returns the folder and the file.
    fn project(tmp: &TempDir) -> (PathBuf, PathBuf) {
        let dir = tmp.path().join("lamp room");
        std::fs::create_dir_all(&dir).unwrap();
        let todo = dir.join("TODO.md");
        std::fs::write(&todo, BODY).unwrap();
        (dir, todo)
    }

    #[test]
    fn open_command_passes_the_path_as_one_argument() {
        let path = Path::new(r"C:\Users\Zoë\Tâche finale\report.html");
        let (program, args) = open_command(path);
        assert_eq!(args.last().map(OsString::as_os_str), Some(path.as_os_str()));
        if cfg!(windows) {
            assert_eq!(program, OsString::from("rundll32.exe"));
            assert_eq!(args.len(), 2);
            assert_eq!(args[0], OsString::from("url.dll,FileProtocolHandler"));
        } else {
            assert_eq!(args.len(), 1);
        }
    }

    #[test]
    fn report_without_html_is_a_usage_error() {
        let tmp = TempDir::new().unwrap();
        let (_dir, todo) = project(&tmp);
        let mut out = Output::with_writers(
            false,
            Box::new(Captured::default()),
            Box::new(Captured::default()),
        );
        let err = run_with_opener(
            args(false, None, false),
            &ctx_for(&todo),
            &mut out,
            &|_| Ok(()),
        )
        .unwrap_err();
        assert_eq!(err.code, ErrorCode::Usage);
    }

    #[test]
    fn open_hands_the_written_page_to_the_opener() {
        let tmp = TempDir::new().unwrap();
        let (dir, todo) = project(&tmp);
        let opened: RefCell<Vec<PathBuf>> = RefCell::new(Vec::new());
        let stdout = Captured::default();
        let mut out = Output::with_writers(
            false,
            Box::new(stdout.clone()),
            Box::new(Captured::default()),
        );
        run_with_opener(
            args(true, None, true),
            &ctx_for(&todo),
            &mut out,
            &|path| {
                opened.borrow_mut().push(path.to_path_buf());
                Ok(())
            },
        )
        .unwrap();
        let opened = opened.into_inner();
        assert_eq!(opened.len(), 1);
        assert!(opened[0].ends_with(Path::new(".todo").join(DEFAULT_FILE)));
        assert!(opened[0].is_file());
        assert!(dir.join(".todo").join(DEFAULT_FILE).is_file());
        let printed = String::from_utf8(stdout.0.borrow().clone()).unwrap();
        assert_eq!(printed, format!("{}\n", opened[0].display()));
    }

    #[test]
    fn a_failed_open_is_a_warning_and_the_page_is_still_written() {
        let tmp = TempDir::new().unwrap();
        let (dir, todo) = project(&tmp);
        let mut out = Output::with_writers(
            true,
            Box::new(Captured::default()),
            Box::new(Captured::default()),
        );
        run_with_opener(
            args(true, None, true),
            &ctx_for(&todo),
            &mut out,
            &|_| Err(io::Error::other("no program")),
        )
        .unwrap();
        assert!(dir.join(".todo").join(DEFAULT_FILE).is_file());
        assert!(
            out.warnings()
                .iter()
                .any(|w| w.starts_with("could not open") && w.contains("no program")),
            "{:?}",
            out.warnings()
        );
    }

    #[test]
    fn all_writes_next_to_the_register_and_hands_the_page_to_the_opener() {
        let tmp = TempDir::new().unwrap();
        // The folder of the register does not exist yet: the default page makes it.
        let register = tmp.path().join("per user").join("projects.json");
        let opened: RefCell<Vec<PathBuf>> = RefCell::new(Vec::new());
        let stdout = Captured::default();
        let mut out = Output::with_writers(
            false,
            Box::new(stdout.clone()),
            Box::new(Captured::default()),
        );
        run_all_with_opener(&register, all_args(None, true), &mut out, &|path| {
            opened.borrow_mut().push(path.to_path_buf());
            Ok(())
        })
        .unwrap();

        let expected = tmp.path().join("per user").join(DEFAULT_ALL_FILE);
        assert_eq!(opened.into_inner(), vec![expected.clone()]);
        let html = fs::read_to_string(&expected).unwrap();
        assert!(html.contains("No project is registered yet."), "{html}");
        let printed = String::from_utf8(stdout.0.borrow().clone()).unwrap();
        assert_eq!(printed, format!("{}\n", expected.display()));
        assert!(!register.exists(), "the report must not create the register");
    }

    #[test]
    fn all_with_out_writes_only_to_the_given_file_and_makes_no_folder() {
        let tmp = TempDir::new().unwrap();
        let register = tmp.path().join("per user").join("projects.json");
        let target = tmp.path().join("no such folder").join("all.html");
        let mut out = Output::with_writers(
            true,
            Box::new(Captured::default()),
            Box::new(Captured::default()),
        );
        let err = run_all_with_opener(
            &register,
            all_args(Some(target.clone()), false),
            &mut out,
            &|_| Ok(()),
        )
        .unwrap_err();
        assert_eq!(err.code, ErrorCode::WriteFailed);
        assert!(!target.exists());
        assert!(!tmp.path().join("per user").exists());

        let target = tmp.path().join("all projects.html");
        run_all_with_opener(
            &register,
            all_args(Some(target.clone()), false),
            &mut out,
            &|_| Ok(()),
        )
        .unwrap();
        assert!(target.is_file());
        assert!(!tmp.path().join("per user").join(DEFAULT_ALL_FILE).exists());
    }

    #[test]
    fn all_with_out_writes_the_project_pages_into_a_folder_named_after_the_page() {
        let tmp = TempDir::new().unwrap();
        let (_dir, todo) = project(&tmp);
        let register = tmp.path().join("per user").join("projects.json");
        fs::create_dir_all(register.parent().unwrap()).unwrap();
        let text = serde_json::json!({
            "format": 1,
            "projects": [{
                "name": "Lamp room",
                "path": todo.display().to_string(),
                "added": "2026-11-01T10:00:00+01:00",
            }],
        });
        fs::write(&register, text.to_string()).unwrap();
        let target = tmp.path().join("Alle Projekte.html");
        let mut out = Output::with_writers(
            false,
            Box::new(Captured::default()),
            Box::new(Captured::default()),
        );

        run_all_with_opener(
            &register,
            all_args(Some(target.clone()), false),
            &mut out,
            &|_| Ok(()),
        )
        .unwrap();

        assert!(
            tmp.path()
                .join("Alle Projekte-pages")
                .join("project-1.html")
                .is_file()
        );
        let html = fs::read_to_string(&target).unwrap();
        assert!(
            html.contains("href=\"Alle%20Projekte-pages/project-1.html\""),
            "{html}"
        );
    }
}
