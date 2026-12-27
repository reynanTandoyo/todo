//! Helpers for the tests of the merge driver: they run it on three versions of a file.
#![allow(dead_code, clippy::expect_used, clippy::panic, clippy::unwrap_used)]

use crate::common::todo_bin;
use std::fs;
use std::path::Path;
use std::process::Output;

pub struct Run {
    pub out: Output,
    pub result: String,
}

pub fn run_driver(dir: &Path, base: &str, ours: &str, theirs: &str) -> Run {
    let (b, o, t) = (dir.join("b.md"), dir.join("o.md"), dir.join("t.md"));
    fs::write(&b, base).unwrap();
    fs::write(&o, ours).unwrap();
    fs::write(&t, theirs).unwrap();
    let out = todo_bin()
        .current_dir(dir)
        .args(["merge-driver", "run"])
        .args([&b, &o, &t])
        .arg("TODO.md")
        .output()
        .unwrap();
    let result = String::from_utf8(fs::read(&o).unwrap()).unwrap();
    Run { out, result }
}

pub fn code(r: &Run) -> i32 {
    r.out.status.code().unwrap()
}
