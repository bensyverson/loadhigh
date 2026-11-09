//! Topics, recipes and code pages, embedded; the routing and rendering behind
//! `ldh help` (design part 07 ▸ Documentation layers).
//!
//! [`help`] takes the words after `ldh help` and gives a typed [`Page`], or a
//! [`HelpError`] that is always a usage error (exit 2) carrying the nearest
//! names and the full list. A page renders to text with [`Page::text`] and
//! to `--json` through serde. Topic and recipe texts are embedded files
//! under `text/` (`include_str!`); code pages are generated from `ldh-diag`'s
//! catalog, with the failing and fixed programs from `text/codes/`.
//!
//! A core crate: it does no I/O, spawns no processes, and assumes no threads
//! and no wall clock (design part 07 ▸ Portability).

// The I/O lints: clippy.toml lists the std I/O surface, and forbid keeps any
// inner allow from switching them off (crates/ldh/tests/core_crates_do_no_io/).
#![forbid(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::dbg_macro,
    clippy::disallowed_methods,
    clippy::disallowed_types
)]

mod code_page;
mod error;
mod exit_codes;
mod near;
mod page;
mod recipe;
mod render;
mod route;
mod text;
mod topic;

pub use error::{HelpError, Layer, USAGE_EXIT};
pub use page::{CodePage, Doc, Example, ExitCodeRow, FixKind, Page, Role, Row};
pub use route::help;
