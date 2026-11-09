//! The `Diagnostic` type, its codes, its rendering (text and JSON) and its
//! remedy strings.
//!
//! Design part 08 is the catalog: [`Code`] has one variant per code row there,
//! with 08's severity, fixability, message and remedy. A diagnostic is plain
//! data; [`text`] and [`json`] render it, the same bytes whether the output is
//! a pipe or a terminal, with color only when the caller asks for it.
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

mod catalog;
mod code;
mod diagnostic;
pub mod json;
mod span;
mod template;
pub mod text;

pub use code::{Code, Fixability, Severity};
pub use diagnostic::{Diagnostic, FixError, TemplateError};
pub use span::{Edit, Label, Span};
pub use template::{FillError, fill};
