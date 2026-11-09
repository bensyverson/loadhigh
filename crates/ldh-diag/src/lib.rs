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

mod catalog;
mod code;
mod diagnostic;
pub mod json;
mod span;
mod template;
pub mod text;

pub use code::{Code, Fixability, Severity};
pub use diagnostic::{Diagnostic, TemplateError};
pub use span::{Edit, Label, Span};
pub use template::{MissingArg, fill};
