//! `todo version` command: the same answer as `todo --version` (REL-7, GitHub issue 10).

use clap::Args as ClapArgs;

use crate::cli::{CommandKind, CommandMeta, Context, VERSION_STRING, VersionJson};
use crate::error::Result;
use crate::output::Output;

/// Metadata for the `version` command.
pub const META: CommandMeta = CommandMeta {
    name: "version",
    summary: "Print the version of todo",
    kind: CommandKind::Read,
    details: "Prints `todo <version> (<commit>)`, exactly what `todo --version` prints, so a script can call `<tool> version` for every tool the same way. With `--json` it returns the version and the commit the program was built from. Reads nothing and takes no lock.",
    examples: &["todo version", "todo version --json"],
};

/// Arguments for `todo version`.
#[derive(Debug, ClapArgs)]
pub struct Args {}

/// Runs `todo version`.
pub fn run(_args: Args, _ctx: &Context, out: &mut Output) -> Result<()> {
    if out.is_json() {
        out.emit_json_ok(
            META.name,
            &VersionJson {
                version: env!("CARGO_PKG_VERSION"),
                commit: env!("TODO_GIT_COMMIT"),
            },
        );
    } else {
        out.write_line(&format!("todo {VERSION_STRING}"));
    }
    Ok(())
}
