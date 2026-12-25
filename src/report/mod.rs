//! The HTML reports for people (T-092, T-094; R-REPORT-1, R-REPORT-2).
//!
//! [`model`] decides what the single-project page shows from the parsed task lists, and [`html`]
//! writes its planning part. None of them changes a document, and the commands that write the files
//! are in `cli::report`.

pub mod html;
pub mod index;
pub mod model;
pub mod page;

pub use model::{Page, build_page};
