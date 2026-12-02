//! Topics, recipes and code pages, embedded; the routing and rendering behind
//! `ldh help` (design part 07 ▸ Documentation layers).
//!
//! [`primer`] is what bare `ldh` prints. [`Verb`] is the verb list the
//! executable parses with, and [`ExitCode`] the house exit codes it ends with.
//! [`help`] takes the words after `ldh help` and gives a typed [`Page`], or a
//! [`HelpError`] that is always a usage error (exit 2) carrying the nearest
//! names and the full list. A page renders to text with [`Page::text`] and
//! to `--json` through serde. Topic and recipe texts are embedded files
//! under `text/` (`include_str!`); code pages are generated from `ldh-diag`'s
//! catalog, with the failing and fixed programs from `text/codes/`; std pages
//! are generated from `ldh-std`'s sources, with a summary and an example
//! from `text/std/`.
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

mod backend_pages;
mod budget_page;
mod code_page;
mod error;
mod error_code;
mod exit_codes;
mod fix_page;
mod fmt_page;
mod interp_pages;
mod lint_page;
mod near;
mod page;
mod play_page;
mod primer;
mod recipe;
mod render;
mod route;
mod std_page;
mod text;
mod topic;
mod verb;
mod version_page;

pub use error::{HelpError, Layer, USAGE_EXIT};
pub use error_code::ErrorCode;
pub use exit_codes::ExitCode;
pub use page::{
    CodePage, CodeRow, Doc, ErrorCodeRow, Example, ExitCodeRow, FixKind, Page, Role, Row, StdKind,
    StdMember, StdModulePage,
};
pub use primer::primer;
pub use route::help;
pub use verb::{Class, Flag, Verb, VerbPage, Worked};
